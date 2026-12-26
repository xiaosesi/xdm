//! yt-dlp 集成：站点判定、格式选择器、探测（-J）、视频任务子进程运行与输出解析。
use crate::engine::VideoTask;
use crate::model::*;
use crate::settings::Settings;
use crate::Inner;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering::{SeqCst};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tauri::Emitter;
use tokio::io::AsyncBufReadExt;

#[cfg(windows)]
fn hide_console(cmd: &mut tokio::process::Command) {
    // tokio::process::Command 在 Windows 上自带 creation_flags，无需引入 CommandExt。
    cmd.creation_flags(0x0800_0000);
}

/// 已知视频站点（yt-dlp 支持 1800+ 站点；这里按常见域名做前置判定）。
const VIDEO_DOMAINS: &[&str] = &[
    "youtube.com",
    "youtu.be",
    "youtube-nocookie.com",
    "bilibili.com",
    "bilibili.tv",
    "b23.tv",
    "douyin.com",
    "iesdouyin.com",
    "v.douyin.com",
    "tiktok.com",
    "vt.tiktok.com",
    "twitter.com",
    "x.com",
    "t.co",
    "instagram.com",
    "facebook.com",
    "fb.watch",
    "vimeo.com",
    "dailymotion.com",
    "twitch.tv",
    "youku.com",
    "iqiyi.com",
    "v.qq.com",
    "weibo.com",
    "weibo.cn",
    "xiaohongshu.com",
    "xhslink.com",
    "kuaishou.com",
    "kuaishou.cn",
    "nicovideo.jp",
    "niconico.com",
    "soundcloud.com",
    "bandcamp.com",
    "mixcloud.com",
    "reddit.com",
    "redd.it",
    "pinterest.com",
    "pixiv.net",
    "ted.com",
    "vk.com",
    "ok.ru",
    "rutube.ru",
    "streamable.com",
    "imgur.com",
    "giphy.com",
    "tumblr.com",
    "linkedin.com",
    "snapchat.com",
    "huya.com",
    "douyu.com",
    "acfun.cn",
    "mgtv.com",
    "ixigua.com",
    "haokan.baidu.com",
    "zhihu.com",
    "sohu.com",
    "iqiyi.com",
    "le.com",
];

pub fn is_video_url(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let Some(host) = u.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let host = host.strip_prefix("m.").unwrap_or(&host).to_string();
    VIDEO_DOMAINS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// `'best'` → `bestvideo+bestaudio/bestvideo.mp4`；`'<h>p'` → `bestvideo[height<=h]+bestaudio/best[height<=h]`；
/// `'audio'` → `bestaudio/best`。
pub fn build_selector(choice: &str) -> String {
    let c = choice.trim();
    if c.is_empty() || c == "best" {
        return "bestvideo+bestaudio/bestvideo.mp4".into();
    }
    if c == "audio" {
        return "bestaudio/best".into();
    }
    if let Some(h) = c.strip_suffix('p') {
        if !h.is_empty() && h.chars().all(|ch| ch.is_ascii_digit()) {
            return format!("bestvideo[height<={h}]+bestaudio/best[height<={h}]");
        }
    }
    "bestvideo+bestaudio/bestvideo.mp4".into()
}

static RE_ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*[A-Za-z]").unwrap());
fn clean(s: &str) -> String {
    RE_ANSI.replace_all(s, "").to_string()
}

fn proxy_args(s: &Settings) -> Vec<String> {
    match s.effective_proxy() {
        Some(p) => vec!["--proxy".into(), p],
        None => vec![],
    }
}

/// 让 yt-dlp 找到解析内核目录里的 ffmpeg/ffprobe/deno：
/// - `--ffmpeg-location <bin>`：合并音视频时不依赖 PATH 里是否有 ffmpeg；
/// - `PATH` 前置 `bin`：YouTube 的 JS 挑战需要 deno，yt-dlp 从 PATH 里找它。
fn apply_kernel_runtime(cmd: &mut tokio::process::Command, inner: &Arc<Inner>) -> Vec<String> {
    let bin = crate::kernel::bin_dir(inner);
    if bin.exists() {
        let mut paths = vec![bin.clone()];
        if let Some(old) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&old));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    // 强制 yt-dlp 以 UTF-8 输出（否则中文 Windows 下管道里是 GBK 字节，含标题的日志行会解码失败）
    cmd.env("PYTHONUTF8", "1");
    cmd.env("PYTHONIOENCODING", "utf-8");
    vec!["--ffmpeg-location".into(), bin.to_string_lossy().to_string()]
}

/// 解一行 yt-dlp 输出：优先按 UTF-8，失败时 Windows 下按系统代码页（中文系统为 GBK）解码，
/// 避免中文标题的文件名在进度窗/日志里变成乱码。
#[cfg(windows)]
fn decode_output_line(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(
            code_page: u32,
            flags: u32,
            mb_str: *const u8,
            cb_multi_byte: i32,
            wide_str: *mut u16,
            cch_wide_char: i32,
        ) -> i32;
    }
    const CP_ACP: u32 = 0;
    unsafe {
        let n = MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), bytes.len() as i32, std::ptr::null_mut(), 0);
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut w = vec![0u16; n as usize];
        let got = MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), bytes.len() as i32, w.as_mut_ptr(), n);
        w.truncate(got.max(0) as usize);
        String::from_utf16_lossy(&w)
    }
}

#[cfg(not(windows))]
fn decode_output_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// 逐行泵出子进程输出：按字节读到换行再宽松转成 UTF-8，任何编码/坏字节都不会中断读取
/// （否则读端提前关闭管道，yt-dlp 下一次写进度会报 `[Errno 22] Invalid argument`）。
async fn pump_lines<R: tokio::io::AsyncRead + Unpin>(
    reader: R,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) {
    let mut reader = tokio::io::BufReader::new(reader);
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) => break,
            Ok(_) => {
                while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
                    buf.pop();
                }
                let line = decode_output_line(&buf);
                if tx.send(line).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

fn cookies_args(inner: &Arc<Inner>) -> Vec<String> {
    let f = inner.data_dir.join("yt-cookies.txt");
    if f.exists() {
        return vec!["--cookies".into(), f.to_string_lossy().to_string()];
    }
    let s = inner.settings.read().unwrap().clone();
    if !s.cookie_browser.is_empty() {
        return vec!["--cookies-from-browser".into(), s.cookie_browser];
    }
    vec![]
}

fn header_args(headers: &Option<HashMap<String, String>>) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(h) = headers {
        for (k, val) in h {
            v.push("--add-header".into());
            v.push(format!("{k}: {val}"));
        }
    }
    v
}

fn unit_mul(u: &str) -> f64 {
    let x = u.trim().to_ascii_lowercase();
    match x.as_str() {
        "b" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0f64.powi(4),
        _ => 1.0,
    }
}

/// 把 `yt-dlp -J` 的原始 JSON 映射成前端 quality.js 读取的结构。
pub fn map_probe_json(v: &Value) -> Value {
    let mut formats: Vec<Value> = Vec::new();
    if let Some(arr) = v.get("formats").and_then(|f| f.as_array()) {
        for f in arr {
            let vcodec = f.get("vcodec").and_then(|x| x.as_str()).unwrap_or("none");
            let acodec = f.get("acodec").and_then(|x| x.as_str()).unwrap_or("none");
            let has_video = !vcodec.is_empty() && vcodec != "none";
            let has_audio = !acodec.is_empty() && acodec != "none";
            if !has_video && !has_audio {
                continue;
            }
            let g = |k: &str| f.get(k).cloned().unwrap_or(Value::Null);
            formats.push(json!({
                "format_id": g("format_id"),
                "height": g("height"),
                "width": g("width"),
                "ext": g("ext"),
                "vcodec": vcodec,
                "acodec": acodec,
                "fps": g("fps"),
                "tbr": g("tbr"),
                "filesize": g("filesize"),
                "filesize_approx": g("filesize_approx"),
                "resolution": g("resolution"),
                "note": g("format_note"),
                "format_note": g("format_note"),
                "hasVideo": has_video,
                "hasAudio": has_audio,
            }));
        }
    }
    let uploader = v.get("uploader").or_else(|| v.get("channel")).cloned().unwrap_or(Value::Null);
    json!({
        "title": v.get("title").cloned().unwrap_or(Value::Null),
        "uploader": uploader,
        "duration": v.get("duration").cloned().unwrap_or(Value::Null),
        "thumbnail": v.get("thumbnail").cloned().unwrap_or(Value::Null),
        "webpage_url": v.get("webpage_url").cloned().unwrap_or(Value::Null),
        "isLive": v.get("is_live").cloned().unwrap_or(json!(false)),
        "formats": formats,
    })
}

fn probe_error(stderr: &str) -> String {
    let mut last_err: Option<String> = None;
    for line in stderr.lines() {
        let l = line.trim();
        if let Some(i) = l.find("ERROR:") {
            let msg = l[i + 6..].trim();
            if !msg.is_empty() {
                last_err = Some(msg.to_string());
            }
        }
    }
    if let Some(e) = last_err {
        return e;
    }
    if let Some(l) = stderr.lines().rev().find(|l| !l.trim().is_empty()) {
        return l.trim().to_string();
    }
    "解析失败（yt-dlp 没有输出）".into()
}

pub async fn probe(
    inner: &Arc<Inner>,
    url: &str,
    headers: Option<HashMap<String, String>>,
) -> Result<Value, String> {
    let exe = crate::kernel::ytdlp_exe(inner);
    if !exe.exists() {
        return Err("需要先升级解析内核（yt-dlp / ffmpeg）".into());
    }
    let s = inner.settings.read().unwrap().clone();
    let mut cmd = tokio::process::Command::new(&exe);
    cmd.kill_on_drop(true);
    cmd.args([
        "-J",
        "--no-warnings",
        "--no-playlist",
        "--no-check-certificates",
        "--socket-timeout",
        "20",
    ]);
    let rt_args = apply_kernel_runtime(&mut cmd, inner);
    cmd.args(rt_args);
    cmd.args(proxy_args(&s));
    cmd.args(cookies_args(inner));
    cmd.args(header_args(&headers));
    cmd.arg("--");
    cmd.arg(url);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    hide_console(&mut cmd);
    let out = match tokio::time::timeout(Duration::from_secs(120), cmd.output()).await {
        Ok(r) => r.map_err(|e| format!("启动 yt-dlp 失败：{e}"))?,
        Err(_) => return Err("解析超时（120 秒）".into()),
    };
    if !out.status.success() {
        let stderr = clean(&String::from_utf8_lossy(&out.stderr));
        return Err(probe_error(&stderr));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let text = stdout.trim();
    let v: Value = match serde_json::from_str::<Value>(text) {
        Ok(v) => v,
        Err(e) => {
            // 个别抽取器会在 JSON 前后打印杂讯：取首 { 到末 } 再试一次
            match (text.find('{'), text.rfind('}')) {
                (Some(a), Some(b)) if b > a => serde_json::from_str::<Value>(&text[a..=b])
                    .map_err(|_| format!("解析输出失败：{e}"))?,
                _ => return Err(format!("解析输出失败：{e}")),
            }
        }
    };
    Ok(map_probe_json(&v))
}

// ============================ 视频任务运行 ============================

static RE_DL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[download\]\s+(\d+(?:\.\d+)?)%\s+of\s+~?\s*([\d.]+)\s*([A-Za-z]+)(?:\s+at\s+([\d.]+)\s*([A-Za-z]+)/s)?").unwrap()
});

fn append_log(inner: &Arc<Inner>, line: &str) {
    let dir = inner.data_dir.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("ytdlp.log")) {
        let _ = writeln!(f, "{line}");
    }
}

fn set_dest(task: &Arc<VideoTask>, path: &str) {
    let p = path.trim().trim_matches('"');
    if p.is_empty() {
        return;
    }
    let pb = Path::new(p);
    if let Some(n) = pb.file_name() {
        *task.filename.lock().unwrap() = n.to_string_lossy().to_string();
    }
    *task.filepath.lock().unwrap() = p.to_string();
    if task.status.load(SeqCst) == ST_CONNECTING {
        task.status.store(ST_DOWNLOADING, SeqCst);
    }
}

async fn process_line(inner: &Arc<Inner>, task: &Arc<VideoTask>, raw: &str) {
    let line = clean(raw).trim_end().to_string();
    if line.is_empty() {
        return;
    }
    append_log(inner, &line);
    let _ = inner.app.emit("task:log", json!({ "id": task.id, "line": line.as_str() }));

    if let Some(c) = RE_DL.captures(&line) {
        let pct: f64 = c[1].parse().unwrap_or(0.0);
        let size = c[2].parse::<f64>().unwrap_or(0.0) * unit_mul(&c[3]);
        task.set_progress(pct / 100.0);
        if size > 0.0 {
            task.total.store(size as u64, SeqCst);
            task.downloaded
                .store(((size * pct / 100.0).min(size)) as u64, SeqCst);
        }
        if let (Some(r), Some(ru)) = (c.get(4), c.get(5)) {
            let sp = r.as_str().parse::<f64>().unwrap_or(0.0) * unit_mul(ru.as_str());
            task.speed.store(sp as u64, SeqCst);
        }
        *task.last_line.lock().unwrap() = Instant::now();
        if task.status.load(SeqCst) == ST_CONNECTING {
            task.status.store(ST_DOWNLOADING, SeqCst);
        }
        return;
    }
    if let Some(rest) = line.strip_prefix("[download] Destination: ") {
        set_dest(task, rest);
        return;
    }
    if let Some(idx) = line.find("Merging formats into \"") {
        let rest = &line[idx + "Merging formats into \"".len()..];
        if let Some(endq) = rest.rfind('"') {
            set_dest(task, &rest[..endq]);
        }
        task.status.store(ST_MERGING, SeqCst);
        return;
    }
    if let Some(idx) = line.find("] Destination: ") {
        set_dest(task, &line[idx + "] Destination: ".len()..]);
        return;
    }
    if let Some(rest) = line.strip_prefix("[download] ") {
        if let Some(p) = rest.strip_suffix(" has already been downloaded") {
            set_dest(task, p);
            return;
        }
    }
    if let Some(e) = line.strip_prefix("ERROR:") {
        let e = e.trim();
        if !e.is_empty() {
            *task.error.lock().unwrap() = Some(e.to_string());
        }
        return;
    }
    // 已在合并：后续的 100% 行不要把它拉回 downloading
    if let Some(rest) = line.strip_prefix("[download] ") {
        if rest.starts_with("100%") && task.status.load(SeqCst) == ST_CONNECTING {
            task.status.store(ST_DOWNLOADING, SeqCst);
        }
    }
}

fn finalize_path(task: &Arc<VideoTask>, dir: &Path, stem: &str) {
    let fp = task.filepath.lock().unwrap().clone();
    if !fp.is_empty() && Path::new(&fp).exists() && !fp.ends_with(".part") {
        return;
    }
    if stem.contains("%(") {
        return; // 模板名无法按前缀扫描，依赖 Dest 行
    }
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with(stem) || n.ends_with(".part") || n.ends_with(".ytdl") || n.ends_with(".tmp") {
                continue;
            }
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let t = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                best = Some((t, p));
            }
        }
    }
    if let Some((_, p)) = best {
        *task.filepath.lock().unwrap() = p.to_string_lossy().to_string();
        if let Some(n) = p.file_name() {
            *task.filename.lock().unwrap() = n.to_string_lossy().to_string();
        }
    }
}

async fn video_worker(
    inner: &Arc<Inner>,
    task: &Arc<VideoTask>,
) -> Result<std::process::ExitStatus, String> {
    let exe = crate::kernel::ytdlp_exe(inner);
    if !exe.exists() {
        return Err("需要先升级解析内核（yt-dlp / ffmpeg）".into());
    }
    let s = inner.settings.read().unwrap().clone();
    let dir = PathBuf::from(&task.dir);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("无法创建保存目录：{e}"))?;

    let given = task.filename.lock().unwrap().clone();
    let g = given.trim().to_string();
    let stem = if g.is_empty() {
        "%(title).150B".to_string()
    } else {
        Path::new(&g)
            .file_stem()
            .map(|x| x.to_string_lossy().to_string())
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| g.clone())
    };
    let out_tpl = dir.join(format!("{stem}.%(ext)s")).to_string_lossy().to_string();

    let mut cmd = tokio::process::Command::new(&exe);
    cmd.kill_on_drop(true);
    cmd.args([
        "--newline",
        "--no-playlist",
        "--no-check-certificates",
        "--no-color",
        "--retries",
        "10",
        "--fragment-retries",
        "10",
        "--concurrent-fragments",
        "4",
        "--socket-timeout",
        "30",
    ]);
    cmd.args(["-f", &task.selector]);
    cmd.arg("-o").arg(&out_tpl);
    let rt_args = apply_kernel_runtime(&mut cmd, inner);
    cmd.args(rt_args);
    cmd.args(proxy_args(&s));
    cmd.args(cookies_args(inner));
    cmd.args(header_args(&task.headers));
    let rate = if task.max_rate > 0 {
        task.max_rate
    } else {
        s.max_rate_kb.saturating_mul(1024)
    };
    if rate > 0 {
        cmd.arg("--limit-rate")
            .arg(format!("{}K", (rate / 1024).max(1)));
    }
    cmd.arg("--").arg(&task.url);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    hide_console(&mut cmd);

    let mut child = cmd.spawn().map_err(|e| format!("启动 yt-dlp 失败：{e}"))?;
    let pid = child.id().unwrap_or(0);
    task.pid.store(pid, SeqCst);
    if task.pause.load(SeqCst) || task.cancel.load(SeqCst) {
        crate::engine::kill_pid(pid);
    }
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    if let Some(so) = stdout {
        let tx2 = tx.clone();
        tauri::async_runtime::spawn(pump_lines(so, tx2));
    }
    if let Some(se) = stderr {
        let tx3 = tx.clone();
        tauri::async_runtime::spawn(pump_lines(se, tx3));
    }
    drop(tx);
    while let Some(line) = rx.recv().await {
        process_line(inner, task, &line).await;
    }
    let status = child
        .wait()
        .await
        .map_err(|e| format!("等待 yt-dlp 退出失败：{e}"))?;
    task.pid.store(0, SeqCst);
    if status.success() && !task.cancel.load(SeqCst) && !task.pause.load(SeqCst) {
        finalize_path(task, &dir, &stem);
    }
    Ok(status)
}

pub async fn run_video_task(inner: Arc<Inner>, task: Arc<VideoTask>) {
    let r = video_worker(&inner, &task).await;
    task.active.store(false, SeqCst);
    if task.cancel.load(SeqCst) {
        return;
    }
    match r {
        Ok(status) => {
            if task.pause.load(SeqCst) {
                task.speed.store(0, SeqCst);
                task.pause.store(false, SeqCst);
                task.status.store(ST_PAUSED, SeqCst);
            } else if status.success() {
                task.speed.store(0, SeqCst);
                // 合并完成后以最终文件大小为准（yt-dlp 的进度只统计最后一个流的字节数）
                let fp = task.filepath.lock().unwrap().clone();
                if let Ok(md) = std::fs::metadata(&fp) {
                    let size = md.len();
                    if size > 0 {
                        task.total.store(size, SeqCst);
                        task.downloaded.store(size, SeqCst);
                    }
                }
                task.set_progress(1.0);
                task.status.store(ST_DONE, SeqCst);
                crate::stats::on_task_done(&inner, task.total.load(SeqCst));
            } else {
                task.speed.store(0, SeqCst);
                let code = status.code().unwrap_or(-1);
                let msg = task
                    .error
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| format!("yt-dlp 退出码 {code}"));
                *task.error.lock().unwrap() = Some(msg);
                task.status.store(ST_ERROR, SeqCst);
            }
            crate::engine::emit_video(&inner, &task);
            crate::engine::save_tasks(&inner);
        }
        Err(e) => {
            task.speed.store(0, SeqCst);
            *task.error.lock().unwrap() = Some(e);
            task.status.store(ST_ERROR, SeqCst);
            crate::engine::emit_video(&inner, &task);
            crate::engine::save_tasks(&inner);
        }
    }
    crate::engine::dispatch(&inner);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors() {
        assert_eq!(build_selector("best"), "bestvideo+bestaudio/bestvideo.mp4");
        assert_eq!(build_selector(""), "bestvideo+bestaudio/bestvideo.mp4");
        assert_eq!(build_selector("audio"), "bestaudio/best");
        assert_eq!(build_selector("1080p"), "bestvideo[height<=1080]+bestaudio/best[height<=1080]");
        assert_eq!(build_selector("720p"), "bestvideo[height<=720]+bestaudio/best[height<=720]");
        assert_eq!(build_selector("weird"), "bestvideo+bestaudio/bestvideo.mp4");
    }

    #[test]
    fn decode_lines() {
        assert_eq!(decode_output_line("ok 中文".as_bytes()), "ok 中文");
        // 中文 Windows 下 yt-dlp 输出 GBK 字节（“中文” = D6 D0 CE C4），不能因非法 UTF-8 丢行
        #[cfg(windows)]
        assert_eq!(decode_output_line(&[0xD6, 0xD0, 0xCE, 0xC4]), "中文");
        assert!(!decode_output_line(&[0x41, 0xFF, 0x42]).is_empty());
    }

    #[test]
    fn video_sites() {
        assert!(is_video_url("https://www.youtube.com/watch?v=abc"));
        assert!(is_video_url("https://youtu.be/abc"));
        assert!(is_video_url("https://m.bilibili.com/video/BV1xx"));
        assert!(is_video_url("https://v.douyin.com/xyz/"));
        assert!(!is_video_url("https://example.com/file.zip"));
        assert!(!is_video_url("not a url"));
    }

    #[test]
    fn probe_mapping() {
        let raw = json!({
            "title": "T",
            "uploader": "U",
            "duration": 12.5,
            "formats": [
                {"format_id":"137","height":1080,"ext":"mp4","vcodec":"avc1","acodec":"none","fps":30,"tbr":4000.0,"filesize":123},
                {"format_id":"251","ext":"webm","vcodec":"none","acodec":"opus","tbr":128.0},
                {"format_id":"sb0","ext":"mhtml","vcodec":"none","acodec":"none"}
            ]
        });
        let m = map_probe_json(&raw);
        let f = m["formats"].as_array().unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!(f[0]["hasVideo"], true);
        assert_eq!(f[0]["hasAudio"], false);
        assert_eq!(f[0]["resolution"], Value::Null);
        assert_eq!(f[1]["hasAudio"], true);
        assert_eq!(m["uploader"], "U");
    }

    #[test]
    fn progress_regex() {
        let c = RE_DL.captures("[download]  12.3% of ~ 45.67MiB at  1.23MiB/s ETA 00:10").unwrap();
        assert_eq!(&c[1], "12.3");
        assert_eq!(&c[2], "45.67");
        assert_eq!(&c[3], "MiB");
        assert_eq!(&c[4], "1.23");
        assert_eq!(&c[5], "MiB");
        let c2 = RE_DL.captures("[download] 100% of 45.67MiB in 00:30").unwrap();
        assert_eq!(&c2[1], "100");
        assert!(c2.get(4).is_none());
        assert!(RE_DL.captures("[download] Destination: C:\\x\\a.mp4").is_none());
    }

    #[test]
    fn units() {
        assert_eq!(unit_mul("MiB"), 1048576.0);
        assert_eq!(unit_mul("KiB"), 1024.0);
        assert_eq!(unit_mul("B"), 1.0);
    }
}