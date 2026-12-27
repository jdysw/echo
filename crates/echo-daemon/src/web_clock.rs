//! 每个站点只在前台区间内有效。心跳不能确认用户在场。
use echo_core::{model::AppId, web::Visit};

#[derive(Default)]
pub struct WebClock {
    open: Option<(u32, Visit)>,
    tentative: Vec<Visit>,
    floor: i64,
}
impl WebClock {
    pub fn close(&mut self, now: i64) {
        if let Some((_, mut v)) = self.open.take() {
            v.end_ts = v.end_ts.min(now);
            if v.start_ts < v.end_ts {
                self.floor = self.floor.max(v.end_ts);
                self.tentative.push(v);
            }
        }
    }
    pub fn update(
        &mut self,
        focus: Option<(AppId, i64)>,
        session: u32,
        domain: Option<String>,
        now: i64,
    ) {
        if domain.is_none() && self.open.as_ref().is_some_and(|(id, _)| *id != session) {
            return;
        }
        if let Some((id, v)) = &mut self.open
            && *id == session
            && Some(&v.domain) == domain.as_ref()
            && now <= v.end_ts
            && now >= v.start_ts
        {
            v.end_ts = now + 35;
            return;
        }
        self.close(now);
        if let (Some((app_id, start)), Some(domain)) = (focus, domain) {
            self.open = Some((
                session,
                Visit {
                    app_id,
                    domain,
                    start_ts: now.max(start).max(self.floor),
                    end_ts: now + 35,
                },
            ));
        }
    }
    pub fn settle(&mut self, cut: i64, discard: bool, out: &mut Vec<Visit>) {
        if discard {
            self.close(cut);
        }
        let mut split = |v: &mut Visit| {
            let end_ts = cut.min(v.end_ts);
            if end_ts > v.start_ts {
                out.push(Visit {
                    end_ts,
                    ..v.clone()
                });
                v.start_ts = end_ts;
            }
            !discard && v.start_ts < v.end_ts
        };
        self.tentative.retain_mut(&mut split);
        if let Some((_, v)) = &mut self.open
            && !split(v)
        {
            self.open = None;
        }
        if discard {
            self.floor = cut;
        }
    }
    pub fn live(&self, now: i64, out: &mut Vec<Visit>) {
        out.extend(self.tentative.iter().cloned());
        if let Some((_, v)) = &self.open
            && now > v.start_ts
            && v.end_ts > v.start_ts
        {
            out.push(Visit {
                end_ts: now.min(v.end_ts),
                ..v.clone()
            });
        }
    }
    pub fn clear(&mut self, domain: Option<&str>, out: &mut Vec<Visit>) {
        let keep = |v: &Visit| domain.is_some_and(|d| d != v.domain);
        if self.open.as_ref().is_some_and(|(_, v)| !keep(v)) {
            self.open = None;
        }
        self.tentative.retain(keep);
        out.retain(keep);
    }
    pub fn remap(&mut self, old: AppId, new: Option<AppId>, out: &mut Vec<Visit>) {
        let apply = |v: &mut Visit| {
            if v.app_id != old {
                return true;
            }
            if let Some(id) = new {
                v.app_id = id;
                true
            } else {
                false
            }
        };
        if let Some((_, v)) = &mut self.open
            && !apply(v)
        {
            self.open = None;
        }
        self.tentative.retain_mut(apply);
        out.retain_mut(apply);
    }
}
