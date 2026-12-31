//! 数据目录：默认 `%LOCALAPPDATA%\Echo`，可用环境变量 `ECHO_DATA_DIR` 覆盖（测试用）。
//!
//! ```text
//! <data_dir>\echo.db
//! <data_dir>\config.toml
//! <data_dir>\logs\
//! ```

use std::io;
use std::path::{Path, PathBuf};

/// 覆盖数据目录的环境变量。
pub const DATA_DIR_ENV: &str = "ECHO_DATA_DIR";

pub const DB_FILE: &str = "echo.db";
pub const CONFIG_FILE: &str = "config.toml";
pub const LOGS_DIR: &str = "logs";

/// 数据目录（不保证存在，需要时调用 [`ensure_dirs`]）。
pub fn data_dir() -> io::Result<PathBuf> {
    if let Some(dir) = std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    match std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        Some(base) => Ok(PathBuf::from(base).join("Echo")),
        None => Err(io::Error::new(
            io::ErrorKind::NotFound,
            "环境变量 LOCALAPPDATA 不存在",
        )),
    }
}

/// 命名管道、命名 Mutex 等进程间对象名字的后缀。
///
/// 没设 [`DATA_DIR_ENV`] 时是空串；设了就是一套独立的 Echo（测试、演示数据），
/// 后缀按数据目录算，保证它不会连上或拦住正在运行的正式实例，例如 `.1a2b3c4d`。
pub fn instance_suffix() -> String {
    match std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()) {
        Some(dir) => suffix_for(&dir.to_string_lossy()),
        None => String::new(),
    }
}

/// 数据目录（大小写不敏感）的 FNV-1a 哈希，取 8 位十六进制。
fn suffix_for(dir: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in dir.trim_end_matches(['\\', '/']).to_lowercase().bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!(".{h:08x}")
}

/// 带上 [`instance_suffix`] 的进程间对象名，例如 `Local\Echo.UI` → `Local\Echo.UI.1a2b3c4d`。
pub fn instance_name(base: &str) -> String {
    format!("{base}{}", instance_suffix())
}

pub fn db_path() -> io::Result<PathBuf> {
    Ok(data_dir()?.join(DB_FILE))
}

pub fn config_path() -> io::Result<PathBuf> {
    Ok(data_dir()?.join(CONFIG_FILE))
}

pub fn logs_dir() -> io::Result<PathBuf> {
    Ok(data_dir()?.join(LOGS_DIR))
}

/// 创建数据目录和 `logs\`，返回数据目录。
pub fn ensure_dirs() -> io::Result<PathBuf> {
    let dir = data_dir()?;
    std::fs::create_dir_all(dir.join(LOGS_DIR))?;
    Ok(dir)
}

/// 判断给定程序目录是否由 Scoop 管理。
/// 同时兼容新版/衍生版 Scoop（`scoop-manifest.json` / `scoop-install.json`）
/// 与官方 Scoop（`manifest.json` + `install.json`）。
pub fn is_scoop_dir(dir: &Path) -> bool {
    dir.join("scoop-manifest.json").exists()
        || dir.join("scoop-install.json").exists()
        || (dir.join("manifest.json").exists() && dir.join("install.json").exists())
}

/// 判断当前可执行文件是否位于 Scoop 管理的安装目录中。
pub fn is_scoop_install() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(is_scoop_dir))
        .unwrap_or(false)
}

/// 将 Scoop 版本目录（如 `apps\echo\0.4.0`）规范化为稳定的 `apps\echo\current` 目录，
/// 确保开机启动注册表项在 `scoop update echo` 后依然有效。
pub fn stable_install_dir(dir: &Path) -> PathBuf {
    if is_scoop_dir(dir)
        && let Some(current) = dir.parent().map(|p| p.join("current"))
        && current.is_dir()
    {
        return current;
    }
    dir.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_is_stable_and_case_insensitive() {
        let a = suffix_for(r"D:\Echo-demo");
        assert_eq!(a.len(), 9);
        assert!(a.starts_with('.'));
        assert_eq!(a, suffix_for(r"d:\echo-demo\"));
        assert_ne!(a, suffix_for(r"D:\Echo-demo2"));
    }

    #[test]
    fn scoop_install_dir_normalizes_to_current() {
        let root = std::env::temp_dir().join(format!("echo-scoop-test-{}", std::process::id()));
        let ver = root.join("0.4.0");
        let cur = root.join("current");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&ver).unwrap();

        // 非 Scoop 目录原样返回
        assert!(!is_scoop_dir(&ver));
        assert_eq!(stable_install_dir(&ver), ver);

        // 官方 Scoop（manifest.json + install.json），无 current 目录时保持原路径
        std::fs::write(ver.join("manifest.json"), "{}").unwrap();
        assert!(!is_scoop_dir(&ver));
        std::fs::write(ver.join("install.json"), "{}").unwrap();
        assert!(is_scoop_dir(&ver));
        assert_eq!(stable_install_dir(&ver), ver);

        // 存在 current 目录时规范化为 current
        std::fs::create_dir_all(&cur).unwrap();
        assert_eq!(stable_install_dir(&ver), cur);

        // scoop-manifest.json 形式，且已在 current 目录内时保持幂等
        std::fs::write(cur.join("scoop-manifest.json"), "{}").unwrap();
        assert!(is_scoop_dir(&cur));
        assert_eq!(stable_install_dir(&cur), cur);

        let _ = std::fs::remove_dir_all(&root);
    }
}
