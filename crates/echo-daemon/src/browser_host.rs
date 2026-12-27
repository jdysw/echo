//! 浏览器只允许发送域名状态。不要把原始 JSON 直接转给 daemon。
#[allow(dead_code)]
mod client;
#[allow(dead_code)]
mod win;
use echo_core::ipc::{Request, Response};
use std::io::{self, Read, Write};
use std::time::Duration;
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    browser: String,
    domain: Option<String>,
}

fn forward(browser: &str, domain: Option<String>) -> bool {
    matches!(
        client::request(
            &Request::WebActivity {
                browser: browser.into(),
                domain,
                session: std::process::id()
            },
            Duration::from_millis(500)
        ),
        Ok(Response::Ok)
    )
}

// Ego 使用 Chrome 的 UA。启动时只查一次父进程链，兼容 Chromium 经 cmd 启动宿主。
fn launched_by_ego() -> bool {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    let snapshot = win::OwnedHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
    if !snapshot.is_valid() {
        return false;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut processes = std::collections::HashMap::new();
    let mut ok = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while ok != 0 {
        processes.insert(
            entry.th32ProcessID,
            (entry.th32ParentProcessID, win::from_wide(&entry.szExeFile)),
        );
        ok = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    ego_ancestor(&processes, std::process::id())
}

fn ego_ancestor(processes: &std::collections::HashMap<u32, (u32, String)>, mut pid: u32) -> bool {
    for _ in 0..4 {
        let Some((parent, _)) = processes.get(&pid) else {
            break;
        };
        let Some((_, name)) = processes.get(parent) else {
            break;
        };
        if name.eq_ignore_ascii_case("ego.exe") {
            return true;
        }
        if ["chrome.exe", "msedge.exe", "firefox.exe"]
            .iter()
            .any(|s| name.eq_ignore_ascii_case(s))
        {
            break;
        }
        pid = *parent;
    }
    false
}

fn serve(last: &mut Option<String>) -> io::Result<()> {
    let ego = launched_by_ego();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let n = u32::from_le_bytes(size) as usize;
        if !(1..=1024).contains(&n) {
            break;
        }
        let mut buf = vec![0; n];
        input.read_exact(&mut buf)?;
        let mut state: State = serde_json::from_slice(&buf)?;
        if ego && state.browser == "chrome.exe" {
            state.browser = "ego.exe".into();
        }
        if !matches!(
            state.browser.as_str(),
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "ego.exe"
        ) || last.as_ref().is_some_and(|prev| prev != &state.browser)
        {
            break;
        }
        let domain = state.domain.as_deref().and_then(echo_core::web::hostname);
        let ok = forward(&state.browser, domain);
        *last = Some(state.browser);
        let reply: &[u8] = if ok {
            br#"{"ok":true}"#
        } else {
            br#"{"ok":false}"#
        };
        output.write_all(&(reply.len() as u32).to_le_bytes())?;
        output.write_all(reply)?;
        output.flush()?;
    }
    Ok(())
}
fn main() {
    win::harden_dll_search();
    let mut last = None;
    let _ = serve(&mut last);
    if let Some(browser) = last {
        forward(&browser, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_browser_wins_when_ego_and_chrome_are_both_running() {
        let mut tree = std::collections::HashMap::from([
            (1, (2, "EchoBrowserHost.exe".into())),
            (2, (3, "cmd.exe".into())),
            (3, (4, "EGO.EXE".into())),
            (4, (0, "chrome.exe".into())),
        ]);
        assert!(ego_ancestor(&tree, 1));
        tree.insert(2, (3, "chrome.exe".into()));
        assert!(!ego_ancestor(&tree, 1));
        assert!(!ego_ancestor(&tree, 99));
    }
}
