//! 36 个 Tauri 命令（命令名逐字对齐原版，参数 camelCase 自动映射）。
use crate::engine::{self, AddOpts};
use crate::kernel;
use crate::model::Snapshot;
use crate::settings::Settings;
use crate::update;
use crate::windows;
use crate::ytdlp;
use crate::Inner;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

// ============================ 1.1 应用 / 杂项 ============================

#[tauri::command]
pub fn app_quit(inner: State<'_, Arc<Inner>>) -> Result<(), String> {
    inner.app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn app_version() -> String {
    crate::APP_VERSION.to_string()
}

#[tauri::command]
pub async fn check_update(inner: State<'_, Arc<Inner>>) -> Result<Value, String> {
    let inner = inner.inner().clone();
    update::fetch(&inner).await
}

#[tauri::command]
pub fn update_skip(inner: State<'_, Arc<Inner>>, version: String) -> Result<(), String> {
    update::add_skip(&inner, &version)?;
    windows::close_dialog(&inner);
    Ok(())
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    let u = url.trim();
    let lower = u.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")) {
        return Err("不支持的链接".into());
    }
    open::that(u).map_err(|e| format!("打开链接失败：{e}"))
}

#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("打开文件失败：路径不存在 {path}"));
    }
    open::that(p).map_err(|e| format!("打开文件失败：{e}"))
}

#[tauri::command]
pub fn clipboard_read() -> String {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .unwrap_or_default()
}

#[tauri::command]
pub fn clipboard_write(text: String) -> bool {
    match arboard::Clipboard::new() {
        Ok(mut c) => c.set_text(text).is_ok(),
        Err(_) => false,
    }
}

// ============================ 1.2 文件 / 目录 ============================

#[tauri::command]
pub async fn choose_dir(inner: State<'_, Arc<Inner>>) -> Result<Option<String>, String> {
    let start = engine::resolve_default_dir(&inner);
    let r = tokio::task::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_directory(start)
            .pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(r.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn choose_save_as(inner: State<'_, Arc<Inner>>, name: String) -> Result<Option<String>, String> {
    let start = engine::resolve_default_dir(&inner);
    let r = tokio::task::spawn_blocking(move || {
        let mut d = rfd::FileDialog::new().set_directory(start);
        if !name.trim().is_empty() {
            d = d.set_file_name(name.trim());
        }
        d.save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(r.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn default_download_dir(inner: State<'_, Arc<Inner>>) -> String {
    engine::resolve_default_dir(&inner)
}

// ============================ 1.3 任务 ============================

#[tauri::command]
pub fn tasks_add(inner: State<'_, Arc<Inner>>, opts: AddOpts) -> Result<u64, String> {
    engine::add_task(&inner, opts)
}

#[tauri::command]
pub fn download_add(
    inner: State<'_, Arc<Inner>>,
    url: String,
    dir: Option<String>,
    filename: Option<String>,
    connections: Option<u32>,
) -> Result<u64, String> {
    engine::add_task(
        &inner,
        AddOpts {
            url,
            dir,
            filename,
            connections,
            ..Default::default()
        },
    )
}

#[tauri::command]
pub fn download_list(inner: State<'_, Arc<Inner>>) -> Vec<Snapshot> {
    engine::all_snapshots(&inner)
}

#[tauri::command]
pub fn download_pause(inner: State<'_, Arc<Inner>>, id: u64) -> Result<(), String> {
    engine::pause_task(&inner, id)
}

#[tauri::command]
pub fn download_resume(inner: State<'_, Arc<Inner>>, id: u64) -> Result<(), String> {
    engine::resume_task(&inner, id)
}

#[tauri::command]
pub fn download_remove(inner: State<'_, Arc<Inner>>, id: u64, delete_file: bool) -> Result<(), String> {
    engine::remove_task(&inner, id, delete_file)
}

#[tauri::command]
pub fn tasks_remove_all(inner: State<'_, Arc<Inner>>, delete_file: bool) -> Result<(), String> {
    engine::remove_all(&inner, delete_file)
}

// ============================ 1.4 视频 / 内核 / Cookies ============================

#[tauri::command]
pub fn is_ytdlp(url: String) -> bool {
    ytdlp::is_video_url(&url)
}

#[tauri::command]
pub async fn ytdlp_probe(
    inner: State<'_, Arc<Inner>>,
    url: String,
    headers: Option<HashMap<String, String>>,
) -> Result<Value, String> {
    let inner = inner.inner().clone();
    ytdlp::probe(&inner, &url, headers).await
}

#[tauri::command]
pub fn ytdlp_build_selector(choice: String) -> String {
    ytdlp::build_selector(&choice)
}

#[tauri::command]
pub fn kernel_ready(inner: State<'_, Arc<Inner>>) -> bool {
    kernel::ready(&inner)
}

#[tauri::command]
pub async fn kernel_install(inner: State<'_, Arc<Inner>>) -> Result<(), String> {
    let inner = inner.inner().clone();
    kernel::install(&inner).await
}

#[tauri::command]
pub async fn kernel_update(inner: State<'_, Arc<Inner>>) -> Result<String, String> {
    let inner = inner.inner().clone();
    kernel::update(&inner).await
}

fn cookies_path(inner: &Inner) -> PathBuf {
    inner.data_dir.join("yt-cookies.txt")
}

#[tauri::command]
pub fn yt_cookies_status(inner: State<'_, Arc<Inner>>) -> Value {
    let p = cookies_path(&inner);
    match std::fs::metadata(&p) {
        Ok(md) => {
            let ms = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            json!({ "saved": true, "updatedAt": ms })
        }
        Err(_) => json!({ "saved": false, "updatedAt": 0 }),
    }
}

/// 解析 + 过滤 Netscape cookies 文本，返回（写入内容，条数）。
pub fn prepare_cookies(text: &str) -> Result<(String, u64), String> {
    let mut body = String::new();
    let mut header_kept = false;
    let mut count: u64 = 0;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#HttpOnly_") {
            if is_cookie_line(rest) {
                body.push_str(line);
                body.push('\n');
                count += 1;
            }
            continue;
        }
        if line.starts_with('#') {
            if !header_kept && line.to_ascii_lowercase().contains("cookie") {
                body.push_str(line);
                body.push('\n');
                header_kept = true;
            }
            continue;
        }
        if is_cookie_line(line) {
            body.push_str(line);
            body.push('\n');
            count += 1;
        }
    }
    if count == 0 {
        return Err("未找到有效的 Cookies 记录（需要 Netscape 格式的 cookies.txt）".into());
    }
    let out = if header_kept {
        body
    } else {
        format!("# Netscape HTTP Cookie File\n{body}")
    };
    Ok((out, count))
}

fn is_cookie_line(line: &str) -> bool {
    let parts: Vec<&str> = line.split('\t').collect();
    parts.len() == 7 && !parts[0].trim().is_empty() && !parts[5].trim().is_empty()
}

fn save_cookies_text(inner: &Inner, text: &str) -> Result<u64, String> {
    let (out, n) = prepare_cookies(text)?;
    let _ = std::fs::create_dir_all(&inner.data_dir);
    std::fs::write(cookies_path(inner), out).map_err(|e| format!("写盘失败：{e}"))?;
    Ok(n)
}

#[tauri::command]
pub async fn yt_cookies_import(inner: State<'_, Arc<Inner>>) -> Result<Option<u64>, String> {
    let start = engine::resolve_default_dir(&inner);
    let picked = tokio::task::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_directory(start)
            .add_filter("cookies.txt", &["txt"])
            .pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let md = std::fs::metadata(&path).map_err(|e| format!("读取 Cookies 失败：{e}"))?;
    if md.len() > 20 * 1024 * 1024 {
        return Err("Cookies 文件过大（超过 20MB）".into());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("读取 Cookies 失败：{e}"))?;
    let n = save_cookies_text(&inner, &text)?;
    Ok(Some(n))
}

#[tauri::command]
pub fn yt_cookies_import_text(inner: State<'_, Arc<Inner>>, text: String) -> Result<u64, String> {
    save_cookies_text(&inner, &text)
}

#[tauri::command]
pub fn yt_cookies_clear(inner: State<'_, Arc<Inner>>) -> Result<(), String> {
    let p = cookies_path(&inner);
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| format!("删除 Cookies 失败：{e}"))?;
    }
    Ok(())
}

// ============================ 1.5 设置 ============================

#[tauri::command]
pub fn settings_get(inner: State<'_, Arc<Inner>>) -> Settings {
    inner.settings.read().unwrap().clone()
}

#[tauri::command]
pub fn settings_save(inner: State<'_, Arc<Inner>>, settings: Settings) -> Result<(), String> {
    let mut s = settings;
    s.normalize();
    s.save(&inner.data_dir)?;
    let prev_max = inner.settings.read().unwrap().max_concurrent;
    {
        let mut g = inner.settings.write().unwrap();
        *g = s.clone();
    }
    {
        use tauri::Emitter;
        let _ = inner.app.emit("settings:changed", &s);
    }
    crate::apply_auto_launch(s.auto_launch);
    if s.max_concurrent > prev_max {
        engine::dispatch(&inner);
    }
    Ok(())
}

// ============================ 1.6 窗口 ============================
// 注意：这 5 个开窗命令必须是 async。同步命令在主线程执行，Windows 下从主线程调用
// WebviewWindowBuilder::build() 会卡在 WebView2 的 wait_with_pump 里永不返回（窗口白屏且关不掉）。

#[tauri::command]
pub async fn win_new_download(inner: State<'_, Arc<Inner>>, prefill: Option<Value>) -> Result<(), String> {
    windows::open_new_download(&inner, prefill.unwrap_or_else(|| json!({})))
}

#[tauri::command]
pub async fn win_open_dialog(
    inner: State<'_, Arc<Inner>>,
    kind: String,
    data: Option<Value>,
) -> Result<(), String> {
    let data = match kind.as_str() {
        "about" => json!({ "version": crate::APP_VERSION }),
        "core" => data.unwrap_or_else(|| json!({})),
        "update" | "update-soft" => data.unwrap_or_else(|| json!({})),
        "extension" => {
            // 把内置的 Chrome 扩展释放到 %APPDATA%\xdm\extension\xdm-chrome，供用户加载
            let dir = match crate::extension::ensure_dir(&inner) {
                Ok(d) => d.to_string_lossy().to_string(),
                Err(e) => {
                    eprintln!("[extension] 导出扩展失败：{e}");
                    String::new()
                }
            };
            json!({ "dir": dir })
        }
        _ => return Ok(()),
    };
    windows::open_dialog(&inner, &kind, data)
}

#[tauri::command]
pub async fn win_open_progress(inner: State<'_, Arc<Inner>>, task_id: u64) -> Result<(), String> {
    let snap = engine::snapshot_of(&inner, task_id);
    windows::open_progress(&inner, task_id, snap)
}

#[tauri::command]
pub async fn win_open_quality(inner: State<'_, Arc<Inner>>, prefill: Option<Value>) -> Result<(), String> {
    windows::open_quality(&inner, prefill.unwrap_or_else(|| json!({})))
}

#[tauri::command]
pub async fn win_open_settings(inner: State<'_, Arc<Inner>>) -> Result<(), String> {
    windows::open_settings(&inner)
}

#[tauri::command]
pub fn win_take_prefill(
    inner: State<'_, Arc<Inner>>,
    window: tauri::WebviewWindow,
) -> Option<Value> {
    windows::take_prefill(&inner, window.label())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_filter() {
        let txt = "# Netscape HTTP Cookie File\r\n# comment\r\n.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tabc\r\n.example.com\tTRUE\t/\tFALSE\t0\tk\tv\r\n#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tHSID\th\r\nbroken line\r\n";
        let (out, n) = prepare_cookies(txt).unwrap();
        assert_eq!(n, 3);
        assert!(out.starts_with("# Netscape HTTP Cookie File\n"));
        assert!(out.contains(".youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tabc"));
        assert!(out.contains("#HttpOnly_.youtube.com"));
        assert!(!out.contains("broken line"));
        assert!(prepare_cookies("only garbage").is_err());
    }
}