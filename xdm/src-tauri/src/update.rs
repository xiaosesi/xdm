//! 更新检查：拉取自建静态 JSON（https://xdm.9tmk.com/update.json），失败静默。
use crate::{Inner, APP_VERSION, UA, UPDATE_URL};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn skip_path(inner: &Inner) -> PathBuf {
    inner.data_dir.join("update_skip.txt")
}

pub fn read_skips(inner: &Inner) -> Vec<String> {
    std::fs::read_to_string(skip_path(inner))
        .map(|t| {
            t.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub fn add_skip(inner: &Inner, version: &str) -> Result<(), String> {
    let v = version.trim();
    if v.is_empty() {
        return Ok(());
    }
    let mut list = read_skips(inner);
    if !list.iter().any(|x| x == v) {
        list.push(v.to_string());
    }
    let _ = std::fs::create_dir_all(&inner.data_dir);
    std::fs::write(skip_path(inner), format!("{}\n", list.join("\n")))
        .map_err(|e| format!("写盘失败：{e}"))
}

pub fn normalize(v: &Value) -> Value {
    let must = v.get("must_update").and_then(|x| x.as_bool()).unwrap_or(false);
    let latest = v
        .get("latest")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let has = v
        .get("has_update")
        .and_then(|x| x.as_bool())
        .unwrap_or_else(|| !latest.is_empty() && latest != APP_VERSION);
    let current = v
        .get("current")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(APP_VERSION)
        .to_string();
    json!({
        "must_update": must,
        "has_update": has,
        "latest": latest,
        "current": current,
        "notes": v.get("notes").cloned().unwrap_or(Value::Null),
        "download_url": v.get("download_url").cloned().unwrap_or(Value::Null),
    })
}

pub async fn fetch(inner: &Arc<Inner>) -> Result<Value, String> {
    let s = inner.settings.read().unwrap().clone();
    let client = crate::engine::build_client(&s)?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let url = format!("{UPDATE_URL}?t={ts}");
    let resp = client
        .get(&url)
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("检查更新失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("检查更新失败：HTTP {}", resp.status().as_u16()));
    }
    let v: Value = resp.json().await.map_err(|e| format!("解析输出失败：{e}"))?;
    Ok(normalize(&v))
}

/// 拉取并按需弹更新对话框；任何失败静默。
pub async fn check_and_notify(inner: &Arc<Inner>) {
    let _guard = inner.update_lock.lock().await;
    let Ok(v) = fetch(inner).await else { return };
    let must = v["must_update"].as_bool().unwrap_or(false);
    let has = v["has_update"].as_bool().unwrap_or(false);
    let latest = v["latest"].as_str().unwrap_or("").to_string();
    let notes = v.get("notes").cloned().unwrap_or(Value::Null);
    let dl = v.get("download_url").cloned().unwrap_or(Value::Null);
    if must {
        let _ = crate::windows::open_dialog(
            inner,
            "update",
            json!({ "notes": notes, "download_url": dl }),
        );
        return;
    }
    if has && !latest.is_empty() && !read_skips(inner).iter().any(|x| x == &latest) {
        let current = v["current"].as_str().unwrap_or(APP_VERSION).to_string();
        let _ = crate::windows::open_dialog(
            inner,
            "update-soft",
            json!({ "latest": latest, "current": current, "notes": notes, "download_url": dl }),
        );
    }
}

/// 启动 3 秒后检查一次，之后每 24 小时一次。
pub fn spawn(inner: Arc<Inner>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            check_and_notify(&inner).await;
            tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_fills_defaults() {
        let v = normalize(&json!({"has_update": true, "latest": "5.0.4"}));
        assert_eq!(v["latest"], "5.0.4");
        assert_eq!(v["current"], APP_VERSION);
        assert_eq!(v["must_update"], false);
        assert_eq!(v["has_update"], true);
        let v2 = normalize(&json!({"must_update": true}));
        assert_eq!(v2["must_update"], true);
        assert_eq!(v2["has_update"], false);
    }
}