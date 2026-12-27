//! 独立迁移，不占用上游 meta.schema_version。
use crate::{
    config::Record,
    model::{AppId, TimeRange},
};
use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub app_id: AppId,
    pub domain: String,
    pub start_ts: i64,
    pub end_ts: i64,
}

pub fn hostname(s: &str) -> Option<String> {
    let name = s.trim_end_matches('.').to_ascii_lowercase();
    if name.len() > 253
        || !name.contains('.')
        || name.parse::<std::net::IpAddr>().is_ok()
        || name.split('.').any(|l| {
            l.is_empty()
                || l.len() > 63
                || l.starts_with('-')
                || l.ends_with('-')
                || !l.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        || name.rsplit('.').next()?.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some(name)
}

pub fn classify(record: &Record, raw: &str) -> Option<String> {
    if !record.web_enabled {
        return None;
    }
    let host = hostname(raw)?;
    if record
        .excluded_sites
        .iter()
        .filter_map(|x| hostname(x.trim()))
        .any(|rule| host == rule || host.strip_suffix(&rule).is_some_and(|p| p.ends_with('.')))
    {
        return None;
    }
    if record.web_subdomains {
        Some(host)
    } else {
        psl::domain_str(&host).map(str::to_owned)
    }
}

pub(crate) fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS personal_web_schema_version(version INTEGER PRIMARY KEY);",
    )?;
    let version: i64 = tx.query_row(
        "SELECT coalesce(max(version),0) FROM personal_web_schema_version",
        [],
        |r| r.get(0),
    )?;
    if version == 0 {
        tx.execute_batch("CREATE TABLE website(id INTEGER PRIMARY KEY, domain TEXT NOT NULL UNIQUE, first_seen INTEGER NOT NULL);
 CREATE TABLE web_span(app_id INTEGER NOT NULL REFERENCES app(id) ON DELETE CASCADE,
 website_id INTEGER NOT NULL REFERENCES website(id) ON DELETE CASCADE,
 start_ts INTEGER NOT NULL,end_ts INTEGER NOT NULL CHECK(end_ts>start_ts));
 CREATE INDEX web_time ON web_span(end_ts);
 CREATE INDEX web_site ON web_span(website_id);
 INSERT INTO personal_web_schema_version VALUES(1);")?;
    } else if version != 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    tx.commit()
}

pub(crate) fn write(tx: &Transaction, visits: &[Visit]) -> rusqlite::Result<()> {
    for v in visits {
        tx.execute(
            "INSERT OR IGNORE INTO website(domain,first_seen) VALUES(?1,?2)",
            params![v.domain, v.start_ts],
        )?;
        let id: i64 = tx.query_row("SELECT id FROM website WHERE domain=?1", [&v.domain], |r| {
            r.get(0)
        })?;
        let args = params![v.app_id, id, v.start_ts, v.end_ts];
        if tx.execute(
            "UPDATE web_span SET end_ts=?4 WHERE app_id=?1 AND website_id=?2 AND end_ts=?3",
            args,
        )? == 0
        {
            tx.execute("INSERT INTO web_span VALUES(?1,?2,?3,?4)", args)?;
        }
    }
    Ok(())
}

pub fn clear(conn: &Connection, domain: Option<&str>) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM web_span WHERE website_id IN (SELECT id FROM website WHERE ?1 IS NULL OR domain=?1)",[domain])?;
    tx.execute(
        "DELETE FROM website WHERE ?1 IS NULL OR domain=?1",
        [domain],
    )?;
    tx.commit()
}

pub type Usage = (AppId, String, i64);
pub fn usage(conn: &Connection, range: TimeRange) -> rusqlite::Result<Vec<Usage>> {
    let mut stmt = conn.prepare(
        "SELECT w.app_id,s.domain,sum(min(w.end_ts,?2)-max(w.start_ts,?1))
 FROM web_span w JOIN website s ON w.website_id=s.id JOIN app a ON w.app_id=a.id
 WHERE a.excluded=0 AND w.end_ts>?1 AND w.start_ts<?2 GROUP BY w.app_id,w.website_id",
    )?;
    stmt.query_map(params![range.start, range.end], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?
    .collect()
}

/// 单独导出，避免常规数据分享意外带出浏览记录。
pub fn export(
    conn: &Connection,
    out: impl std::io::Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut csv = csv::Writer::from_writer(out);
    csv.write_record(["browser", "domain", "start_unix", "end_unix"])?;
    let mut stmt=conn.prepare("SELECT a.exe_name,s.domain,w.start_ts,w.end_ts FROM web_span w JOIN website s ON w.website_id=s.id JOIN app a ON w.app_id=a.id WHERE a.excluded=0 ORDER BY w.start_ts")?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })? {
        csv.serialize(row?)?;
    }
    csv.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy() {
        let mut r = Record::default();
        assert_eq!(classify(&r, "github.com"), None);
        r.web_enabled = true;
        r.excluded_sites.push("private.example.com".into());
        for x in [
            "localhost",
            "10.1.1.1",
            "a.b/path",
            "user@a.com",
            "https://x.com",
            "a.b:8080",
            "x.PRIVATE.example.com",
            "private.example.com",
            "a.b?query",
            "a.b#hash",
        ] {
            assert_eq!(classify(&r, x), None);
        }
        assert_eq!(
            classify(&r, "Docs.Example.com.cn.").as_deref(),
            Some("example.com.cn")
        );
        r.web_subdomains = true;
        assert_eq!(
            classify(&r, "notprivate.example.com").as_deref(),
            Some("notprivate.example.com")
        );
    }
    #[test]
    fn stored() {
        use crate::{
            Db,
            model::{FlushBatch, NewApp},
        };
        let mut db = Db::open_in_memory().unwrap();
        let id = db
            .ensure_app(
                &NewApp {
                    exe_path: "chrome.exe".into(),
                    exe_name: "chrome.exe".into(),
                    display_name: None,
                    icon: None,
                },
                0,
            )
            .unwrap();
        for t in [10, 20] {
            db.write_batch(&FlushBatch {
                web: vec![Visit {
                    app_id: id,
                    domain: "github.com".into(),
                    start_ts: t,
                    end_ts: t + 10,
                }],
                ..Default::default()
            })
            .unwrap();
        }
        let range = TimeRange::new(13, 26);
        assert_eq!(
            usage(db.conn(), range).unwrap(),
            vec![(id, "github.com".into(), 13)]
        );
        let mut csv = vec![];
        export(db.conn(), &mut csv).unwrap();
        assert!(
            String::from_utf8(csv)
                .unwrap()
                .contains("chrome.exe,github.com,10,30")
        );
        db.set_app_excluded(id, true).unwrap();
        assert!(usage(db.conn(), range).unwrap().is_empty());
        clear(db.conn(), Some("github.com")).unwrap();
        assert_eq!(
            db.conn()
                .query_row("SELECT count(*) FROM web_span", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
