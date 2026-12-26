//! settings.json：18 个字段、默认值、校验上下限、代理 URL。
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub default_connections: u32,
    pub max_concurrent: u32,
    pub hf_connection_cap: u32,
    pub hf_token: String,
    pub default_dir: String,
    pub max_rate_kb: u64,
    pub show_progress_on_start: bool,
    pub auto_launch: bool,
    pub usage_stats: bool,
    pub ask_video_quality: bool,
    pub lang: String,
    pub proxy_enabled: bool,
    pub proxy_type: String,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_user: String,
    pub proxy_pass: String,
    pub cookie_browser: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            default_connections: 8,
            max_concurrent: 3,
            hf_connection_cap: 4,
            hf_token: String::new(),
            default_dir: String::new(),
            max_rate_kb: 0,
            show_progress_on_start: true,
            auto_launch: false,
            usage_stats: false, // 原版默认 true；本实现默认关闭（仅本地统计）
            ask_video_quality: true,
            lang: "zh-CN".into(),
            proxy_enabled: false,
            proxy_type: "http".into(),
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_user: String::new(),
            proxy_pass: String::new(),
            cookie_browser: String::new(),
        }
    }
}

impl Settings {
    /// 把越界值夹回允许范围（设置保存前调用）。
    pub fn normalize(&mut self) {
        self.default_connections = self.default_connections.clamp(1, 64);
        self.max_concurrent = self.max_concurrent.clamp(1, 20);
        self.hf_connection_cap = self.hf_connection_cap.min(64);
        self.hf_token = self.hf_token.trim().to_string();
        self.default_dir = self.default_dir.trim().to_string();
        self.max_rate_kb = self.max_rate_kb.min(1_000_000);
        self.proxy_host = self.proxy_host.trim().to_string();
        self.proxy_port = self.proxy_port.trim().to_string();
        if !self.proxy_port.is_empty() {
            match self.proxy_port.parse::<u16>() {
                Ok(p) if p >= 1 => self.proxy_port = p.to_string(),
                _ => self.proxy_port.clear(),
            }
        }
        self.proxy_user = self.proxy_user.trim().to_string();
        if !matches!(self.proxy_type.as_str(), "http" | "https" | "socks5" | "socks4") {
            self.proxy_type = "http".into();
        }
        if !matches!(self.lang.as_str(), "zh-CN" | "zh-TW" | "en") {
            self.lang = "zh-CN".into();
        }
        if !matches!(
            self.cookie_browser.as_str(),
            "" | "chrome" | "edge" | "firefox" | "brave" | "chromium"
        ) {
            self.cookie_browser.clear();
        }
    }

    /// 仅「设置里显式启用并填写了 host」的自定义代理；未启用时返回 None。
    pub fn explicit_proxy(&self) -> Option<String> {
        if !self.proxy_enabled || self.proxy_host.is_empty() {
            return None;
        }
        let port = if self.proxy_port.is_empty() {
            match self.proxy_type.as_str() {
                "https" => "443",
                "socks5" | "socks4" => "1080",
                _ => "8080",
            }
            .to_string()
        } else {
            self.proxy_port.clone()
        };
        let auth = if !self.proxy_user.is_empty() {
            if self.proxy_pass.is_empty() {
                format!("{}@", self.proxy_user)
            } else {
                format!("{}:{}@", self.proxy_user, self.proxy_pass)
            }
        } else {
            String::new()
        };
        Some(format!(
            "{}://{}{}:{}",
            self.proxy_type, auth, self.proxy_host, port
        ))
    }

    /// 实际生效的代理：优先用设置里显式启用的自定义代理；未启用时跟随系统代理（与浏览器一致，
    /// 这样 YouTube / GitHub 等走系统代理的下载和视频解析不用再手填一遍）。
    pub fn effective_proxy(&self) -> Option<String> {
        self.explicit_proxy().or_else(system_proxy)
    }
}

/// 把 Windows 注册表里的 ProxyServer 值整理成 `scheme://host:port`。
/// 支持 `127.0.0.1:7890` 以及按协议分段的 `http=127.0.0.1:7890;https=127.0.0.1:7890;socks=...`。
pub fn parse_system_proxy(server: &str) -> Option<String> {
    let s = server.trim();
    if s.is_empty() {
        return None;
    }
    let mut chosen: Option<(String, String)> = None; // (key, value)
    if s.contains('=') {
        let mut http = None;
        let mut https = None;
        let mut socks = None;
        let mut any = None;
        for part in s.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            if v.is_empty() {
                continue;
            }
            match k.as_str() {
                "https" => https = Some(v.to_string()),
                "http" => http = Some(v.to_string()),
                "socks" => socks = Some(v.to_string()),
                _ => {}
            }
            if any.is_none() {
                any = Some((k, v.to_string()));
            }
        }
        chosen = https.map(|v| ("https".to_string(), v))
            .or_else(|| http.map(|v| ("http".to_string(), v)))
            .or_else(|| socks.map(|v| ("socks".to_string(), v)))
            .or(any);
    }
    let (key, raw) = chosen.unwrap_or_else(|| ("http".to_string(), s.to_string()));
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let url = if raw.contains("://") {
        raw.to_string()
    } else if key == "socks" {
        format!("socks5://{raw}")
    } else {
        format!("http://{raw}")
    };
    // 校验确实是 host[:port] 形式（避免把异常注册表值直接塞给下载器）
    let parsed = url::Url::parse(&url).ok()?;
    if parsed.host_str().unwrap_or("").is_empty() {
        return None;
    }
    Some(url)
}

/// 读取系统代理：Windows 用 WinINet 设置（ProxyEnable + ProxyServer，与 Chrome/Edge 一致）；
/// 其他平台退化为环境变量。未开启或无代理时返回 None。
#[cfg(windows)]
pub fn system_proxy() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
        .ok()?;
    let enabled: u32 = key.get_value("ProxyEnable").unwrap_or(0);
    if enabled == 0 {
        return None;
    }
    let server: String = key.get_value("ProxyServer").ok()?;
    parse_system_proxy(&server)
}

#[cfg(not(windows))]
pub fn system_proxy() -> Option<String> {
    for k in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        if let Ok(v) = std::env::var(k) {
            let v = v.trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

impl Settings {
    pub fn load(data_dir: &Path) -> Settings {
        let p = data_dir.join("settings.json");
        match std::fs::read_to_string(&p) {
            Ok(txt) => match serde_json::from_str::<Settings>(&txt) {
                Ok(mut s) => {
                    s.normalize();
                    s
                }
                Err(_) => Settings::default(),
            },
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let _ = std::fs::create_dir_all(data_dir);
        let p = data_dir.join("settings.json");
        let txt = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, txt).map_err(|e| format!("写盘失败：{e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert_eq!(s.default_connections, 8);
        assert_eq!(s.max_concurrent, 3);
        assert_eq!(s.hf_connection_cap, 4);
        assert_eq!(s.hf_token, "");
        assert_eq!(s.max_rate_kb, 0);
        assert!(s.show_progress_on_start);
        assert!(!s.auto_launch);
        assert!(!s.usage_stats, "usageStats 默认必须为 false");
        assert!(s.ask_video_quality);
        assert_eq!(s.lang, "zh-CN");
        assert!(!s.proxy_enabled);
        assert_eq!(s.proxy_type, "http");
        assert_eq!(s.cookie_browser, "");
    }

    #[test]
    fn normalize_clamps() {
        let mut s = Settings {
            default_connections: 999,
            max_concurrent: 0,
            hf_connection_cap: 200,
            proxy_type: "ftp".into(),
            lang: "fr".into(),
            cookie_browser: "opera".into(),
            ..Default::default()
        };
        s.normalize();
        assert_eq!(s.default_connections, 64);
        assert_eq!(s.max_concurrent, 1);
        assert_eq!(s.hf_connection_cap, 64);
        assert_eq!(s.proxy_type, "http");
        assert_eq!(s.lang, "zh-CN");
        assert_eq!(s.cookie_browser, "");
    }

    #[test]
    fn partial_json_fills_defaults() {
        let s: Settings = serde_json::from_str(r#"{"defaultConnections":16,"unknownField":1}"#).unwrap();
        assert_eq!(s.default_connections, 16);
        assert_eq!(s.max_concurrent, 3);
        assert!(!s.usage_stats);
    }

    #[test]
    fn proxy_url() {
        let mut s = Settings::default();
        assert!(s.explicit_proxy().is_none());
        s.proxy_enabled = true;
        s.proxy_host = "127.0.0.1".into();
        s.proxy_port = "7890".into();
        assert_eq!(s.explicit_proxy().unwrap(), "http://127.0.0.1:7890");
        s.proxy_type = "socks5".into();
        s.proxy_user = "u".into();
        s.proxy_pass = "p".into();
        assert_eq!(s.explicit_proxy().unwrap(), "socks5://u:p@127.0.0.1:7890");
    }

    #[test]
    fn system_proxy_parsing() {
        assert_eq!(parse_system_proxy("127.0.0.1:10808").unwrap(), "http://127.0.0.1:10808");
        assert_eq!(
            parse_system_proxy("http=127.0.0.1:7890;https=127.0.0.1:7891").unwrap(),
            "http://127.0.0.1:7891"
        );
        assert_eq!(
            parse_system_proxy("socks=127.0.0.1:1080").unwrap(),
            "socks5://127.0.0.1:1080"
        );
        assert!(parse_system_proxy("").is_none());
        assert!(parse_system_proxy("   ").is_none());
        // 不吞掉显式自定义代理的优先级
        let mut s = Settings::default();
        s.proxy_enabled = true;
        s.proxy_host = "10.0.0.9".into();
        s.proxy_port = "8080".into();
        assert_eq!(s.effective_proxy().unwrap(), "http://10.0.0.9:8080");
    }
}