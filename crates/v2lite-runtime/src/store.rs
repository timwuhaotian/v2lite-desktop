//! 配置持久化：分享链接文本 + 当前选中节点下标。
//!
//! 配置目录：macOS `~/Library/Application Support/v2lite/`，Windows `%APPDATA%/v2lite/`，
//! 环境变量 `V2LITE_CONFIG_DIR` 可覆盖（测试/高级用户用）。

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use crate::error::StoreError;

const LINKS_FILE: &str = "links.txt";
const SELECTED_FILE: &str = "selected.txt";

/// 极简配置存储。`new()` 会确保存储目录存在。
pub struct Store;

impl Store {
    /// 打开（必要时创建）配置目录。
    ///
    /// # Errors
    /// 配置目录不可定位或创建失败时返回 [`StoreError`]。
    pub fn new() -> Result<Store, StoreError> {
        fs::create_dir_all(config_dir()?)?;
        Ok(Store)
    }

    /// 保存导入的分享链接文本。写失败只记日志，不打断界面。
    pub fn save_links(&self, links: &str) {
        if let Err(e) = write_file(LINKS_FILE, links.as_bytes()) {
            log::warn!("保存链接配置失败：{e}");
        }
    }

    /// 读取分享链接文本；不存在或读失败返回 `None`。
    #[must_use]
    pub fn load_links(&self) -> Option<String> {
        match config_dir() {
            Ok(dir) => fs::read_to_string(dir.join(LINKS_FILE)).ok(),
            Err(e) => {
                log::warn!("定位配置目录失败：{e}");
                None
            }
        }
    }

    /// 保存当前选中节点下标。写失败只记日志，不打断界面。
    pub fn save_selected(&self, index: usize) {
        if let Err(e) = write_file(SELECTED_FILE, index.to_string().as_bytes()) {
            log::warn!("保存选中节点失败：{e}");
        }
    }

    /// 读取当前选中节点下标；不存在或解析失败返回 `None`。
    #[must_use]
    pub fn load_selected(&self) -> Option<usize> {
        let dir = config_dir().ok()?;
        let text = fs::read_to_string(dir.join(SELECTED_FILE)).ok()?;
        text.trim().parse::<usize>().ok()
    }
}

fn write_file(name: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let dir = config_dir()?;
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(name), bytes)?;
    Ok(())
}

/// 配置目录：`V2LITE_CONFIG_DIR` → 平台默认。
pub(crate) fn config_dir() -> Result<PathBuf, StoreError> {
    #[cfg(test)]
    if let Some(dir) = tests_support::TEST_DIR.get() {
        return Ok(dir.clone());
    }
    config_dir_from(|key| std::env::var_os(key))
}

/// 可注入环境查询的配置目录解析（测试用；`get("V2LITE_CONFIG_DIR")` 优先）。
pub(crate) fn config_dir_from(get: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, StoreError> {
    if let Some(dir) = get("V2LITE_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = get("HOME") {
        return Ok(PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("v2lite"));
    }
    #[cfg(windows)]
    if let Some(appdata) = get("APPDATA") {
        return Ok(PathBuf::from(appdata).join("v2lite"));
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    if let Some(home) = get("HOME") {
        return Ok(PathBuf::from(home).join(".v2lite").join("config"));
    }
    Err(StoreError::NoConfigDir)
}

#[cfg(test)]
mod tests_support {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    // edition 2024 中 `std::env::set_var` 是 unsafe，而工作区 `unsafe_code = deny`，
    // 测试无法直接改进程环境变量，故用 OnceLock 注入「V2LITE_CONFIG_DIR 指向临时目录」的效果。
    pub static TEST_DIR: OnceLock<PathBuf> = OnceLock::new();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("v2lite-store-test-{}-{nanos}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn os(value: PathBuf) -> OsString {
        value.into_os_string()
    }

    fn assert_dir(resolved: Result<PathBuf, StoreError>, expected: &std::path::Path) {
        match resolved {
            Ok(dir) => assert_eq!(dir.as_path(), expected),
            Err(e) => panic!("解析配置目录失败：{e}"),
        }
    }

    #[test]
    fn config_dir_env_override_wins() {
        let temp = temp_dir();
        let resolved = config_dir_from(|key| {
            if key == "V2LITE_CONFIG_DIR" {
                Some(os(temp.clone()))
            } else {
                None
            }
        });
        assert_dir(resolved, &temp);
        let _ = fs::remove_dir_all(&temp);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn config_dir_defaults_under_home_on_macos() {
        let resolved = config_dir_from(|key| {
            if key == "HOME" {
                Some(OsString::from("/Users/someone"))
            } else {
                None
            }
        });
        assert_dir(
            resolved,
            std::path::Path::new("/Users/someone/Library/Application Support/v2lite"),
        );
    }

    #[test]
    fn store_roundtrip_via_env_override() {
        // 模拟 V2LITE_CONFIG_DIR 指向临时目录（见 tests_support 注释）。
        let temp = temp_dir();
        let resolved = config_dir_from(|key| {
            if key == "V2LITE_CONFIG_DIR" {
                Some(os(temp.clone()))
            } else {
                None
            }
        });
        assert_dir(resolved, &temp);
        let _ = tests_support::TEST_DIR.set(temp.clone());

        let store = match Store::new() {
            Ok(store) => store,
            Err(e) => panic!("Store::new 失败：{e}"),
        };
        assert!(store.load_links().is_none());
        assert!(store.load_selected().is_none());

        let links = "vmess://abc\nvless://def\nss://ghi";
        store.save_links(links);
        store.save_selected(3);

        assert_eq!(store.load_links().unwrap_or_default(), links);
        assert_eq!(store.load_selected(), Some(3));
        assert!(temp.join(LINKS_FILE).is_file());
        assert!(temp.join(SELECTED_FILE).is_file());

        let _ = fs::remove_dir_all(&temp);
    }
}
