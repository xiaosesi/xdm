//! stats.json：仅本地计数，默认关闭（settings.usageStats=false 时不读写），无任何网络上报。
use crate::Inner;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stats {
    pub launches: u64,
    pub tasks_added: u64,
    pub tasks_done: u64,
    pub bytes_downloaded: u64,
}

impl Stats {
    pub fn load(data_dir: &Path) -> Stats {
        let p = data_dir.join("stats.json");
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) {
        let _ = std::fs::create_dir_all(data_dir);
        let p = data_dir.join("stats.json");
        if let Ok(txt) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, txt);
        }
    }
}

fn enabled(inner: &Arc<Inner>) -> bool {
    inner.settings.read().map(|s| s.usage_stats).unwrap_or(false)
}

pub fn on_launch(inner: &Arc<Inner>) {
    if !enabled(inner) {
        return;
    }
    let mut s = inner.stats.lock().unwrap();
    s.launches += 1;
    s.save(&inner.data_dir);
}

pub fn on_task_added(inner: &Arc<Inner>) {
    if !enabled(inner) {
        return;
    }
    let mut s = inner.stats.lock().unwrap();
    s.tasks_added += 1;
    s.save(&inner.data_dir);
}

pub fn on_task_done(inner: &Arc<Inner>, bytes: u64) {
    if !enabled(inner) {
        return;
    }
    let mut s = inner.stats.lock().unwrap();
    s.tasks_done += 1;
    s.bytes_downloaded = s.bytes_downloaded.saturating_add(bytes);
    s.save(&inner.data_dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join("xdm-stats-test");
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Stats::load(&dir);
        s.launches += 1;
        s.tasks_added += 2;
        s.bytes_downloaded += 1024;
        s.save(&dir);
        let back = Stats::load(&dir);
        assert_eq!(back.launches, 1);
        assert_eq!(back.tasks_added, 2);
        assert_eq!(back.bytes_downloaded, 1024);
        let _ = std::fs::remove_dir_all(&dir);
    }
}