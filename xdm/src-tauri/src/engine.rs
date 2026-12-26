//! HTTP 分段下载引擎 + 任务表（HTTP / 视频）+ 调度 + tasks.json 持久化。
use crate::model::*;
use crate::settings::Settings;
use crate::{Inner, UA};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::fs::OpenOptions;

// ============================ 任务结构 ============================

pub struct HttpTask {
    pub id: u64,
    pub url: String,
    pub dir: String,
    pub filename: Mutex<String>,
    pub filepath: Mutex<String>,
    pub title: Mutex<String>,
    pub headers: Option<HashMap<String, String>>,
    pub connections: AtomicU32,
    pub max_rate: u64,
    pub kind: &'static str,
    pub status: AtomicU8,
    pub error: Mutex<Option<String>>,
    pub total: AtomicU64,
    pub speed: AtomicU64,
    pub segments: Mutex<Vec<Segment>>,
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
    pub abort: AtomicBool,
    pub active: AtomicBool,
    pub last_bytes: AtomicU64,
    pub last_tick: Mutex<Instant>,
}

impl HttpTask {
    pub fn snapshot(&self) -> Snapshot {
        let segs = self.segments.lock().unwrap().clone();
        let total = self.total.load(SeqCst);
        let mut downloaded: u64 = segs.iter().map(|s| s.cur.saturating_sub(s.start)).sum();
        if total > 0 && downloaded > total {
            downloaded = total;
        }
        let progress = if total > 0 {
            (downloaded as f64 / total as f64).min(1.0)
        } else {
            0.0
        };
        Snapshot {
            id: self.id,
            kind: self.kind.to_string(),
            url: self.url.clone(),
            dir: self.dir.clone(),
            filename: self.filename.lock().unwrap().clone(),
            filepath: self.filepath.lock().unwrap().clone(),
            title: self.title.lock().unwrap().clone(),
            status: status_str(self.status.load(SeqCst), false).to_string(),
            error: self.error.lock().unwrap().clone(),
            progress,
            downloaded,
            total,
            speed: self.speed.load(SeqCst),
            bytes: 0,
            segments: if segs.is_empty() { None } else { Some(segs) },
            connections: self.connections.load(SeqCst),
            headers: self.headers.clone(),
            max_rate: self.max_rate,
            format_selector: String::new(),
        }
    }
}

pub struct VideoTask {
    pub id: u64,
    pub url: String,
    pub dir: String,
    pub kind: &'static str,
    pub selector: String,
    pub connections: u32,
    pub max_rate: u64,
    pub headers: Option<HashMap<String, String>>,
    pub title: Mutex<String>,
    pub filename: Mutex<String>,
    pub filepath: Mutex<String>,
    pub status: AtomicU8,
    pub error: Mutex<Option<String>>,
    pub total: AtomicU64,
    pub downloaded: AtomicU64,
    pub speed: AtomicU64,
    pub progress: AtomicU64, // f64 bits
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
    pub active: AtomicBool,
    pub pid: AtomicU32,
    pub last_bytes: AtomicU64,
    pub last_tick: Mutex<Instant>,
    pub last_line: Mutex<Instant>,
}

impl VideoTask {
    pub fn set_progress(&self, p: f64) {
        self.progress.store(p.clamp(0.0, 1.0).to_bits(), SeqCst);
    }
    pub fn progress(&self) -> f64 {
        f64::from_bits(self.progress.load(SeqCst))
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            id: self.id,
            kind: self.kind.to_string(),
            url: self.url.clone(),
            dir: self.dir.clone(),
            filename: self.filename.lock().unwrap().clone(),
            filepath: self.filepath.lock().unwrap().clone(),
            title: self.title.lock().unwrap().clone(),
            status: status_str(self.status.load(SeqCst), true).to_string(),
            error: self.error.lock().unwrap().clone(),
            progress: self.progress(),
            downloaded: self.downloaded.load(SeqCst),
            total: self.total.load(SeqCst),
            speed: self.speed.load(SeqCst),
            bytes: 0,
            segments: None,
            connections: self.connections,
            headers: self.headers.clone(),
            max_rate: self.max_rate,
            format_selector: self.selector.clone(),
        }
    }
}

// ============================ 事件 ============================

pub fn emit_http(inner: &Arc<Inner>, t: &HttpTask) {
    let _ = inner.app.emit("task:update", t.snapshot());
}
pub fn emit_video(inner: &Arc<Inner>, t: &VideoTask) {
    let _ = inner.app.emit("task:update", t.snapshot());
}

pub fn snapshot_of(inner: &Arc<Inner>, id: u64) -> Option<Snapshot> {
    if let Some(t) = inner.http.lock().unwrap().get(&id) {
        return Some(t.snapshot());
    }
    if let Some(t) = inner.video.lock().unwrap().get(&id) {
        return Some(t.snapshot());
    }
    None
}

pub fn all_snapshots(inner: &Arc<Inner>) -> Vec<Snapshot> {
    let mut v: Vec<Snapshot> = Vec::new();
    for t in inner.http.lock().unwrap().values() {
        v.push(t.snapshot());
    }
    for t in inner.video.lock().unwrap().values() {
        v.push(t.snapshot());
    }
    v.sort_by_key(|s| s.id);
    v
}

// ============================ 客户端与请求头 ============================

pub fn is_hf(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
        .map(|h| h == "huggingface.co" || h.ends_with(".huggingface.co") || h == "hf.co" || h.ends_with(".hf.co"))
        .unwrap_or(false)
}

pub fn build_client(settings: &Settings) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder()
        .user_agent(UA)
        .connect_timeout(Duration::from_secs(20))
        .tcp_nodelay(true)
        .pool_max_idle_per_host(64);
    if let Some(p) = settings.effective_proxy() {
        b = b.proxy(reqwest::Proxy::all(&p).map_err(|e| format!("代理配置无效：{e}"))?);
    }
    b.build().map_err(|e| format!("网络客户端初始化失败：{e}"))
}

fn apply_task_headers(
    mut rb: reqwest::RequestBuilder,
    url: &str,
    headers: &Option<HashMap<String, String>>,
    settings: &Settings,
) -> reqwest::RequestBuilder {
    rb = rb.header("User-Agent", UA);
    let mut has_auth = false;
    if let Some(h) = headers {
        for (k, v) in h {
            if k.eq_ignore_ascii_case("authorization") {
                has_auth = true;
            }
            rb = rb.header(k.as_str(), v.as_str());
        }
    }
    if !has_auth && !settings.hf_token.is_empty() && is_hf(url) {
        rb = rb.header("Authorization", format!("Bearer {}", settings.hf_token));
    }
    rb
}

fn effective_connections(task: &HttpTask, settings: &Settings) -> u32 {
    let mut n = task.connections.load(SeqCst).clamp(1, 64);
    if is_hf(&task.url) && settings.hf_token.is_empty() && settings.hf_connection_cap > 0 {
        n = n.min(settings.hf_connection_cap).max(1);
    }
    n
}

fn effective_rate(task_max_rate: u64, settings: &Settings) -> u64 {
    if task_max_rate > 0 {
        task_max_rate
    } else {
        settings.max_rate_kb.saturating_mul(1024)
    }
}

// ============================ 命名 / 解析辅助 ============================

pub fn parse_cr_total(v: &str) -> Option<u64> {
    // "bytes 0-0/12345"
    let (_, total) = v.rsplit_once('/')?;
    total.trim().parse::<u64>().ok()
}

pub fn parse_cr_start(v: &str) -> Option<u64> {
    // "bytes 100-199/12345"
    let rest = v.split_whitespace().nth(1)?;
    let (start, _) = rest.split_once('-')?;
    start.trim().parse::<u64>().ok()
}

pub fn parse_cd_filename(cd: &str) -> Option<String> {
    // filename*=UTF-8''%xx 优先于 filename="..."
    for part in cd.split(';') {
        let p = part.trim();
        if p.len() > 10 && p[..10].eq_ignore_ascii_case("filename*=") {
            let raw = p[10..].trim().trim_matches('"');
            let val = raw.splitn(2, "''").nth(1).unwrap_or(raw);
            let dec = percent_encoding::percent_decode_str(val).decode_utf8_lossy().to_string();
            if !dec.trim().is_empty() {
                return Some(dec);
            }
        }
    }
    for part in cd.split(';') {
        let p = part.trim();
        if p.len() > 9 && p[..9].eq_ignore_ascii_case("filename=") {
            let raw = p[9..].trim().trim_matches('"');
            let dec = percent_encoding::percent_decode_str(raw).decode_utf8_lossy().to_string();
            if !dec.trim().is_empty() {
                return Some(dec);
            }
        }
    }
    None
}

pub fn mime_ext(ct: &str) -> Option<&'static str> {
    let m = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    Some(match m.as_str() {
        "application/pdf" => "pdf",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "video/mp4" => "mp4",
        "video/x-matroska" => "mkv",
        "video/webm" => "webm",
        "video/mp2t" => "ts",
        "audio/mpeg" => "mp3",
        "audio/mp4" => "m4a",
        "audio/flac" => "flac",
        "audio/wav" => "wav",
        "application/zip" => "zip",
        "application/x-7z-compressed" => "7z",
        "application/x-rar-compressed" => "rar",
        "application/vnd.android.package-archive" => "apk",
        "application/x-msdownload" => "exe",
        "application/x-msdos-program" => "exe",
        "application/vnd.microsoft.portable-executable" => "exe",
        "text/plain" => "txt",
        "text/html" => "html",
        "application/json" => "json",
        "application/xml" | "text/xml" => "xml",
        "application/octet-stream" => return None,
        _ => return None,
    })
}

fn has_ext(name: &str) -> bool {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[i + 1..].chars().all(|c| c.is_ascii_alphanumeric()) && name.len() - i <= 6,
        _ => false,
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if (c as u32) < 32 => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_end_matches(['.', ' ']).to_string();
    if out.is_empty() {
        return String::new();
    }
    let stem_upper = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(
        stem_upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "COM2" | "COM3" | "COM4" | "LPT1" | "LPT2" | "LPT3"
    ) {
        out.insert(0, '_');
    }
    out
}

pub fn filename_from_url(url: &str) -> String {
    if let Ok(u) = url::Url::parse(url) {
        let seg = u.path_segments().and_then(|s| s.last()).unwrap_or("");
        let dec = percent_encoding::percent_decode_str(seg).decode_utf8_lossy().to_string();
        let n = sanitize_filename(&dec);
        if !n.is_empty() {
            return n;
        }
    }
    String::new()
}

/// filename* > filename > URL 末段 > MIME 后缀（README 的优先级）。
pub fn pick_filename(cd: Option<&str>, url: &str, ct: Option<&str>) -> String {
    let mut n = cd.and_then(parse_cd_filename).map(|s| sanitize_filename(&s)).unwrap_or_default();
    if n.is_empty() {
        n = filename_from_url(url);
    }
    if n.is_empty() {
        n = "download".to_string();
    }
    if !has_ext(&n) {
        if let Some(ext) = ct.and_then(mime_ext) {
            n.push('.');
            n.push_str(ext);
        } else {
            // 下载程序类通用回退
        }
    }
    n
}

// ============================ 速率限制 ============================

pub struct RateLimiter {
    rate: u64,
    start: Instant,
    bytes: u64,
}

impl RateLimiter {
    pub fn new(rate: u64) -> Self {
        RateLimiter {
            rate,
            start: Instant::now(),
            bytes: 0,
        }
    }
    pub async fn acquire(&mut self, n: u64) {
        if self.rate == 0 {
            return;
        }
        self.bytes += n;
        let expected = Duration::from_secs_f64(self.bytes as f64 / self.rate as f64);
        let elapsed = self.start.elapsed();
        if expected > elapsed {
            tokio::time::sleep(expected - elapsed).await;
        }
    }
}

// ============================ HTTP 任务运行 ============================

enum HttpEnd {
    Paused,
    Error(String),
}

enum SegErr {
    Cancelled,
    Retry(String),
    Fatal(String),
}

fn part_path_of(task: &HttpTask) -> Option<PathBuf> {
    let fname = task.filename.lock().unwrap().clone();
    if fname.is_empty() {
        return None;
    }
    Some(Path::new(&task.dir).join(format!("{fname}.tdmpart")))
}

pub fn save_part(task: &HttpTask) {
    let Some(p) = part_path_of(task) else { return };
    let segs = task.segments.lock().unwrap().clone();
    if segs.is_empty() {
        return;
    }
    let fname = task.filename.lock().unwrap().clone();
    let total = task.total.load(SeqCst);
    let pf = PartFile::from_segments(&task.url, &fname, total, task.connections.load(SeqCst), &segs);
    let Ok(txt) = serde_json::to_string(&pf) else { return };
    let tmp = p.with_extension("tdmpart.tmp");
    if std::fs::write(&tmp, &txt).is_ok() {
        if std::fs::rename(&tmp, &p).is_err() {
            let _ = std::fs::write(&p, &txt);
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::write(&p, &txt);
    }
}

async fn send_probe(task: &HttpTask, client: &reqwest::Client, settings: &Settings) -> Result<reqwest::Response, String> {
    let rb = client
        .get(&task.url)
        .header("Range", "bytes=0-0")
        .header("Accept-Encoding", "identity");
    let rb = apply_task_headers(rb, &task.url, &task.headers, settings);
    rb.send().await.map_err(|e| format!("连接失败：{e}"))
}

async fn resolve(inner: &Arc<Inner>, task: &Arc<HttpTask>, client: &reqwest::Client, settings: &Settings) -> Result<(), String> {
    let _ = inner;
    let mut fname = task.filename.lock().unwrap().clone();
    let resp = send_probe(task, client, settings).await?;
    let status = resp.status();
    let cd = resp.headers().get("content-disposition").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let ct = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let range_ok: bool;
    let total: Option<u64>;
    if status.as_u16() == 206 {
        let t = resp.headers().get("content-range").and_then(|v| v.to_str().ok()).and_then(parse_cr_total);
        range_ok = t.unwrap_or(0) != 0;
        total = t;
    } else if status.is_success() {
        total = resp.content_length().filter(|n| *n > 0);
        range_ok = false;
    } else {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    drop(resp);

    if fname.trim().is_empty() {
        fname = pick_filename(cd.as_deref(), &task.url, ct.as_deref());
    } else {
        fname = sanitize_filename(&fname);
        if fname.is_empty() {
            fname = pick_filename(cd.as_deref(), &task.url, ct.as_deref());
        } else if !has_ext(&fname) {
            if let Some(ext) = ct.as_deref().and_then(mime_ext) {
                fname.push('.');
                fname.push_str(ext);
            }
        }
    }
    if fname.is_empty() {
        fname = "download".into();
    }

    let dir = PathBuf::from(&task.dir);
    tokio::fs::create_dir_all(&dir).await.map_err(|e| format!("无法创建保存目录：{e}"))?;
    let filepath = dir.join(&fname);

    let total_u64 = total.unwrap_or(0);
    let conns = effective_connections(task, settings);
    let mut segs: Vec<Segment> = Vec::new();
    let mut restored = false;
    if range_ok && total_u64 > 0 {
        let part_path = dir.join(format!("{fname}.tdmpart"));
        if let Ok(txt) = std::fs::read_to_string(&part_path) {
            if let Ok(part) = serde_json::from_str::<PartFile>(&txt) {
                if part.valid()
                    && part.url == task.url
                    && part.filename == fname
                    && part.total == total_u64
                    && filepath.exists()
                {
                    segs = restore_segments(&part);
                    restored = true;
                }
            }
        }
    }
    if segs.is_empty() {
        segs = build_segments(Some(total_u64), conns, range_ok);
    }

    if restored {
        OpenOptions::new()
            .write(true)
            .open(&filepath)
            .await
            .map_err(|e| format!("打开文件失败：{e}"))?;
    } else {
        let f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&filepath)
            .await
            .map_err(|e| format!("写盘失败：{e}"))?;
        if range_ok && total_u64 > 0 {
            f.set_len(total_u64).await.map_err(|e| format!("写盘失败：{e}"))?;
        }
        drop(f);
    }

    *task.filename.lock().unwrap() = fname;
    *task.filepath.lock().unwrap() = filepath.to_string_lossy().to_string();
    task.total.store(total_u64, SeqCst);
    task.connections.store(conns, SeqCst);
    *task.segments.lock().unwrap() = segs;
    save_part(task);
    Ok(())
}

async fn download_once(
    task: &Arc<HttpTask>,
    idx: usize,
    cur: u64,
    end: u64,
    client: &reqwest::Client,
    limiter: &Arc<tokio::sync::Mutex<RateLimiter>>,
    settings: &Settings,
) -> Result<(), SegErr> {
    let finite = end != u64::MAX;
    let mut rb = client.get(&task.url).header("Accept-Encoding", "identity");
    if finite {
        rb = rb.header("Range", format!("bytes={cur}-{end}"));
    }
    let rb = apply_task_headers(rb, &task.url, &task.headers, settings);
    let resp = rb.send().await.map_err(|e| SegErr::Retry(format!("请求失败：{e}")))?;
    let status = resp.status().as_u16();
    if status == 416 {
        if finite && cur > end {
            return Ok(());
        }
        return Err(SegErr::Fatal("HTTP 416".into()));
    }
    if status == 200 && finite && cur != 0 {
        return Err(SegErr::Fatal("服务器忽略 Range 请求，无法分段下载".into()));
    }
    if status != 206 && status != 200 {
        return Err(SegErr::Retry(format!("HTTP {status}")));
    }
    if status == 206 {
        if let Some(cr) = resp.headers().get("content-range").and_then(|v| v.to_str().ok()) {
            if let Some(st) = parse_cr_start(cr) {
                if st != cur {
                    return Err(SegErr::Fatal(format!("服务器返回的分段起点不一致（{st} != {cur}）")));
                }
            }
        }
    }
    let filepath = task.filepath.lock().unwrap().clone();
    if filepath.is_empty() {
        return Err(SegErr::Fatal("保存路径为空".into()));
    }
    let mut f = OpenOptions::new()
        .write(true)
        .open(&filepath)
        .await
        .map_err(|e| SegErr::Fatal(format!("打开文件失败：{e}")))?;
    let mut stream = resp.bytes_stream();
    let mut pos = cur;
    while let Some(chunk) = stream.next().await {
        if task.cancel.load(SeqCst) || task.abort.load(SeqCst) || task.pause.load(SeqCst) {
            return Err(SegErr::Cancelled);
        }
        let chunk = chunk.map_err(|e| SegErr::Retry(format!("读取失败：{e}")))?;
        let mut data: &[u8] = &chunk;
        if finite {
            let remain = end.saturating_sub(pos).saturating_add(1);
            if data.len() as u64 > remain {
                data = &data[..remain as usize];
            }
        }
        if data.is_empty() {
            break;
        }
        limiter.lock().await.acquire(data.len() as u64).await;
        f.seek(std::io::SeekFrom::Start(pos))
            .await
            .map_err(|e| SegErr::Fatal(format!("写盘失败：{e}")))?;
        f.write_all(data)
            .await
            .map_err(|e| SegErr::Fatal(format!("写盘失败：{e}")))?;
        pos += data.len() as u64;
        {
            let mut segs = task.segments.lock().unwrap();
            segs[idx].cur = pos;
            if finite && pos > end {
                segs[idx].done = true;
            }
        }
        if finite && pos > end {
            return Ok(());
        }
    }
    if !finite {
        task.segments.lock().unwrap()[idx].done = true;
        return Ok(());
    }
    if pos > end {
        return Ok(());
    }
    Err(SegErr::Retry("连接提前关闭".into()))
}

async fn segment_worker(
    task: Arc<HttpTask>,
    idx: usize,
    client: reqwest::Client,
    limiter: Arc<tokio::sync::Mutex<RateLimiter>>,
    settings: Settings,
) -> Result<(), String> {
    let mut attempt: u32 = 0;
    loop {
        if task.cancel.load(SeqCst) || task.abort.load(SeqCst) || task.pause.load(SeqCst) {
            return Ok(());
        }
        let (cur, end, done) = {
            let segs = task.segments.lock().unwrap();
            let s = &segs[idx];
            (s.cur, s.end, s.done)
        };
        if done || (end != u64::MAX && cur > end) {
            task.segments.lock().unwrap()[idx].done = true;
            return Ok(());
        }
        match download_once(&task, idx, cur, end, &client, &limiter, &settings).await {
            Ok(()) => {
                let mut segs = task.segments.lock().unwrap();
                if segs[idx].end == u64::MAX || segs[idx].cur > segs[idx].end {
                    segs[idx].done = true;
                }
                return Ok(());
            }
            Err(SegErr::Cancelled) => return Ok(()),
            Err(SegErr::Retry(msg)) => {
                attempt += 1;
                if attempt > 5 {
                    return Err(msg);
                }
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
            }
            Err(SegErr::Fatal(msg)) => return Err(msg),
        }
    }
}

async fn finalize(task: &Arc<HttpTask>) -> Result<(), String> {
    let total = task.total.load(SeqCst);
    let filepath = task.filepath.lock().unwrap().clone();
    if total > 0 && !filepath.is_empty() {
        if let Ok(f) = OpenOptions::new().write(true).open(&filepath).await {
            let _ = f.set_len(total).await;
            let _ = f.sync_all().await;
        }
    }
    if let Some(p) = part_path_of(task) {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

async fn http_worker(inner: &Arc<Inner>, task: &Arc<HttpTask>) -> Result<(), HttpEnd> {
    let settings = inner.settings.read().unwrap().clone();
    let client = build_client(&settings).map_err(HttpEnd::Error)?;

    let need_resolve = task.segments.lock().unwrap().is_empty() || task.filename.lock().unwrap().is_empty();
    if need_resolve {
        task.status.store(ST_CONNECTING, SeqCst);
        emit_http(inner, task);
        resolve(inner, task, &client, &settings).await.map_err(HttpEnd::Error)?;
    }
    if task.cancel.load(SeqCst) {
        return Ok(());
    }
    if task.pause.load(SeqCst) {
        return Err(HttpEnd::Paused);
    }
    task.abort.store(false, SeqCst);
    task.status.store(ST_DOWNLOADING, SeqCst);
    emit_http(inner, task);
    save_part(task);

    let segs = task.segments.lock().unwrap().clone();
    let rate = effective_rate(task.max_rate, &settings);
    let limiter = Arc::new(tokio::sync::Mutex::new(RateLimiter::new(rate)));
    let mut set = tokio::task::JoinSet::new();
    for (idx, s) in segs.iter().enumerate() {
        if s.done {
            continue;
        }
        set.spawn(segment_worker(
            task.clone(),
            idx,
            client.clone(),
            limiter.clone(),
            settings.clone(),
        ));
    }
    let mut err: Option<String> = None;
    while let Some(r) = set.join_next().await {
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if err.is_none() {
                    err = Some(e);
                }
                task.abort.store(true, SeqCst);
            }
            Err(je) => {
                if err.is_none() {
                    err = Some(format!("内部错误：{je}"));
                }
                task.abort.store(true, SeqCst);
            }
        }
    }
    if task.cancel.load(SeqCst) {
        return Ok(());
    }
    if task.pause.load(SeqCst) {
        return Err(HttpEnd::Paused);
    }
    if let Some(e) = err {
        return Err(HttpEnd::Error(e));
    }
    finalize(task).await.map_err(HttpEnd::Error)?;
    task.speed.store(0, SeqCst);
    task.status.store(ST_DONE, SeqCst);
    emit_http(inner, task);
    crate::stats::on_task_done(inner, task.total.load(SeqCst));
    Ok(())
}

async fn run_http(inner: Arc<Inner>, task: Arc<HttpTask>) {
    let r = http_worker(&inner, &task).await;
    task.active.store(false, SeqCst);
    if task.cancel.load(SeqCst) {
        return;
    }
    match r {
        Ok(()) => {
            // 完成：把最终状态（done / filepath / progress）落进 tasks.json，避免重启后恢复成暂停任务
            save_tasks(&inner);
        }
        Err(HttpEnd::Paused) => {
            let cur = task.status.load(SeqCst);
            if cur == ST_CONNECTING || cur == ST_DOWNLOADING {
                task.speed.store(0, SeqCst);
                task.pause.store(false, SeqCst);
                task.abort.store(false, SeqCst);
                task.status.store(ST_PAUSED, SeqCst);
                save_part(&task);
                emit_http(&inner, &task);
                save_tasks(&inner);
            }
        }
        Err(HttpEnd::Error(msg)) => {
            let cur = task.status.load(SeqCst);
            if cur == ST_CONNECTING || cur == ST_DOWNLOADING {
                task.speed.store(0, SeqCst);
                task.abort.store(false, SeqCst);
                *task.error.lock().unwrap() = Some(msg);
                task.status.store(ST_ERROR, SeqCst);
                save_part(&task);
                emit_http(&inner, &task);
                save_tasks(&inner);
            }
        }
    }
    dispatch(&inner);
}

// ============================ 视频任务公共辅助 ============================

pub fn kill_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.output();
}

// ============================ 调度 ============================

enum Pick {
    Http(Arc<HttpTask>),
    Video(Arc<VideoTask>),
}

pub fn dispatch(inner: &Arc<Inner>) {
    let maxc = inner.settings.read().unwrap().max_concurrent.max(1) as usize;
    loop {
        let mut working = 0usize;
        {
            let http = inner.http.lock().unwrap();
            for t in http.values() {
                let c = t.status.load(SeqCst);
                if (c == ST_CONNECTING || c == ST_DOWNLOADING) && t.active.load(SeqCst) {
                    working += 1;
                }
            }
        }
        {
            let video = inner.video.lock().unwrap();
            for t in video.values() {
                let c = t.status.load(SeqCst);
                if (c == ST_CONNECTING || c == ST_DOWNLOADING || c == ST_MERGING) && t.active.load(SeqCst) {
                    working += 1;
                }
            }
        }
        if working >= maxc {
            return;
        }
        let mut best: Option<(u64, Pick)> = None;
        {
            let http = inner.http.lock().unwrap();
            for (id, t) in http.iter() {
                if t.status.load(SeqCst) == ST_QUEUED && !t.active.load(SeqCst) {
                    best = Some((*id, Pick::Http(t.clone())));
                    break;
                }
            }
        }
        {
            let video = inner.video.lock().unwrap();
            for (id, t) in video.iter() {
                if t.status.load(SeqCst) == ST_QUEUED && !t.active.load(SeqCst) {
                    if best.as_ref().map(|(bid, _)| *id < *bid).unwrap_or(true) {
                        best = Some((*id, Pick::Video(t.clone())));
                    }
                    break;
                }
            }
        }
        let Some((_, pick)) = best else { return };
        match pick {
            Pick::Http(t) => {
                if t.active.compare_exchange(false, true, SeqCst, SeqCst).is_ok() {
                    t.pause.store(false, SeqCst);
                    t.abort.store(false, SeqCst);
                    t.status.store(ST_CONNECTING, SeqCst);
                    emit_http(inner, &t);
                    tauri::async_runtime::spawn(run_http(inner.clone(), t));
                    working += 1;
                    if working >= maxc {
                        return;
                    }
                }
            }
            Pick::Video(t) => {
                if t.active.compare_exchange(false, true, SeqCst, SeqCst).is_ok() {
                    t.pause.store(false, SeqCst);
                    t.status.store(ST_CONNECTING, SeqCst);
                    emit_video(inner, &t);
                    tauri::async_runtime::spawn(crate::ytdlp::run_video_task(inner.clone(), t));
                    working += 1;
                    if working >= maxc {
                        return;
                    }
                }
            }
        }
    }
}

// ============================ 增删改 ============================

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AddOpts {
    pub url: String,
    pub dir: Option<String>,
    pub filename: Option<String>,
    pub kind: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub connections: Option<u32>,
    pub max_rate: Option<u64>,
    pub start_paused: Option<bool>,
    pub format_selector: Option<String>,
    pub title: Option<String>,
    pub open_progress: Option<bool>,
}

pub fn resolve_default_dir(inner: &Arc<Inner>) -> String {
    let s = inner.settings.read().unwrap().clone();
    if !s.default_dir.trim().is_empty() {
        return s.default_dir.clone();
    }
    use tauri::Manager;
    if let Ok(d) = inner.app.path().download_dir() {
        return d.to_string_lossy().to_string();
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return Path::new(&profile).join("Downloads").to_string_lossy().to_string();
    }
    ".".to_string()
}

pub fn add_task(inner: &Arc<Inner>, o: AddOpts) -> Result<u64, String> {
    let url = o.url.trim().to_string();
    if url.is_empty() {
        return Err("URL 不能为空".into());
    }
    let parsed = url::Url::parse(&url).map_err(|_| format!("无效的 URL：{url}"))?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(format!("不支持的链接协议：{scheme}"));
    }
    let settings = inner.settings.read().unwrap().clone();
    let dir = o
        .dir
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| resolve_default_dir(inner));
    let connections = o.connections.unwrap_or(settings.default_connections).clamp(1, 64);
    let kind: &'static str = match o.kind.as_deref() {
        Some("hls") => "hls",
        Some("dash") => "dash",
        Some("ytdlp") => "ytdlp",
        _ => "http",
    };
    let start_paused = o.start_paused.unwrap_or(false);
    let id = inner.next_id.fetch_add(1, SeqCst);
    let init_status = if start_paused { ST_PAUSED } else { ST_QUEUED };
    let title = o.title.unwrap_or_default();
    let filename = o.filename.unwrap_or_default();
    let max_rate = o.max_rate.unwrap_or(0);
    if kind == "http" {
        let task = Arc::new(HttpTask {
            id,
            url,
            dir,
            filename: Mutex::new(filename),
            filepath: Mutex::new(String::new()),
            title: Mutex::new(title),
            headers: o.headers,
            connections: AtomicU32::new(connections),
            max_rate,
            kind: "http",
            status: AtomicU8::new(init_status),
            error: Mutex::new(None),
            total: AtomicU64::new(0),
            speed: AtomicU64::new(0),
            segments: Mutex::new(Vec::new()),
            pause: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            abort: AtomicBool::new(false),
            active: AtomicBool::new(false),
            last_bytes: AtomicU64::new(0),
            last_tick: Mutex::new(Instant::now()),
        });
        inner.http.lock().unwrap().insert(id, task.clone());
        emit_http(inner, &task);
    } else {
        let sel = o.format_selector.unwrap_or_default();
        let selector = if sel.trim().is_empty() {
            "bestvideo+bestaudio/bestvideo.mp4".to_string()
        } else {
            sel
        };
        let task = Arc::new(VideoTask {
            id,
            url: url.clone(),
            dir,
            kind,
            selector,
            connections,
            max_rate,
            headers: o.headers.clone(),
            title: Mutex::new(title),
            filename: Mutex::new(filename),
            filepath: Mutex::new(String::new()),
            status: AtomicU8::new(init_status),
            error: Mutex::new(None),
            total: AtomicU64::new(0),
            downloaded: AtomicU64::new(0),
            speed: AtomicU64::new(0),
            progress: AtomicU64::new(0.0f64.to_bits()),
            pause: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            active: AtomicBool::new(false),
            pid: AtomicU32::new(0),
            last_bytes: AtomicU64::new(0),
            last_tick: Mutex::new(Instant::now()),
            last_line: Mutex::new(Instant::now() - Duration::from_secs(10)),
        });
        inner.video.lock().unwrap().insert(id, task.clone());
        emit_video(inner, &task);
        if kind == "ytdlp" {
            let inner2 = inner.clone();
            let t2 = task.clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(info) = crate::ytdlp::probe(&inner2, &t2.url, t2.headers.clone()).await {
                    let formats = info.get("formats").and_then(|f| f.as_array()).cloned().unwrap_or_default();
                    // chosen：最高清的 video 格式（缺省退到最高 tbr）
                    let mut chosen = serde_json::Map::new();
                    let best = formats
                        .iter()
                        .filter(|f| f.get("hasVideo").and_then(|b| b.as_bool()).unwrap_or(false) && f.get("height").map(|h| !h.is_null()).unwrap_or(false))
                        .max_by_key(|f| f.get("height").and_then(|h| h.as_u64()).unwrap_or(0));
                    if let Some(b) = best {
                        if let Some(h) = b.get("height").and_then(|h| h.as_u64()) {
                            chosen.insert("resolution".into(), json!(format!("{h}p")));
                        }
                        if let Some(tbr) = b.get("tbr") {
                            chosen.insert("bandwidth".into(), tbr.clone());
                        }
                    }
                    let payload = json!({
                        "id": t2.id,
                        "info": { "chosen": chosen, "variants": formats }
                    });
                    let _ = inner2.app.emit("task:info", payload);
                }
            });
        }
    }
    crate::stats::on_task_added(inner);
    save_tasks(inner);
    if !start_paused {
        dispatch(inner);
    }
    Ok(id)
}

pub fn pause_task(inner: &Arc<Inner>, id: u64) -> Result<(), String> {
    let th = inner.http.lock().unwrap().get(&id).cloned();
    if let Some(t) = th {
        let st = t.status.load(SeqCst);
        match st {
            ST_QUEUED => {
                t.status.store(ST_PAUSED, SeqCst);
                emit_http(inner, &t);
                save_tasks(inner);
                dispatch(inner);
            }
            ST_CONNECTING | ST_DOWNLOADING => {
                t.pause.store(true, SeqCst);
            }
            _ => {}
        }
        return Ok(());
    }
    let tv = inner.video.lock().unwrap().get(&id).cloned();
    if let Some(t) = tv {
        let st = t.status.load(SeqCst);
        match st {
            ST_QUEUED => {
                t.status.store(ST_PAUSED, SeqCst);
                emit_video(inner, &t);
                save_tasks(inner);
                dispatch(inner);
            }
            ST_CONNECTING | ST_DOWNLOADING | ST_MERGING => {
                t.pause.store(true, SeqCst);
                kill_pid(t.pid.load(SeqCst));
            }
            _ => {}
        }
        return Ok(());
    }
    Err(format!("任务不存在：{id}"))
}

pub fn resume_task(inner: &Arc<Inner>, id: u64) -> Result<(), String> {
    let th = inner.http.lock().unwrap().get(&id).cloned();
    if let Some(t) = th {
        let st = t.status.load(SeqCst);
        if st == ST_PAUSED || st == ST_ERROR {
            t.pause.store(false, SeqCst);
            t.abort.store(false, SeqCst);
            *t.error.lock().unwrap() = None;
            t.status.store(ST_QUEUED, SeqCst);
            emit_http(inner, &t);
            save_tasks(inner);
            dispatch(inner);
        }
        return Ok(());
    }
    let tv = inner.video.lock().unwrap().get(&id).cloned();
    if let Some(t) = tv {
        let st = t.status.load(SeqCst);
        if st == ST_PAUSED || st == ST_ERROR {
            t.pause.store(false, SeqCst);
            *t.error.lock().unwrap() = None;
            t.status.store(ST_QUEUED, SeqCst);
            emit_video(inner, &t);
            save_tasks(inner);
            dispatch(inner);
        }
        return Ok(());
    }
    Err(format!("任务不存在：{id}"))
}

pub fn remove_task(inner: &Arc<Inner>, id: u64, delete_file: bool) -> Result<(), String> {
    let th = inner.http.lock().unwrap().remove(&id);
    let tv = inner.video.lock().unwrap().remove(&id);
    if th.is_none() && tv.is_none() {
        return Ok(());
    }
    if let Some(t) = th {
        t.cancel.store(true, SeqCst);
        if delete_file {
            let fp = t.filepath.lock().unwrap().clone();
            if !fp.is_empty() {
                let _ = std::fs::remove_file(&fp);
            }
            if let Some(p) = part_path_of(&t) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    if let Some(t) = tv {
        t.cancel.store(true, SeqCst);
        kill_pid(t.pid.load(SeqCst));
        if delete_file {
            let fp = t.filepath.lock().unwrap().clone();
            if !fp.is_empty() {
                let _ = std::fs::remove_file(&fp);
            }
            let dir = PathBuf::from(&t.dir);
            let fname = t.filename.lock().unwrap().clone();
            let stem = Path::new(&fname)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if !stem.is_empty() {
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let n = e.file_name().to_string_lossy().to_string();
                        if n.starts_with(&stem)
                            && (n.ends_with(".part") || n.ends_with(".ytdl") || n.contains(".part-Frag"))
                        {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                }
            }
        }
    }
    let _ = inner.app.emit("task:remove", json!({ "id": id }));
    save_tasks(inner);
    dispatch(inner);
    Ok(())
}

pub fn remove_all(inner: &Arc<Inner>, delete_file: bool) -> Result<(), String> {
    let mut ids: Vec<u64> = inner.http.lock().unwrap().keys().copied().collect();
    ids.extend(inner.video.lock().unwrap().keys().copied());
    ids.sort_unstable();
    for id in ids {
        let _ = remove_task(inner, id, delete_file);
    }
    Ok(())
}

// ============================ tasks.json ============================

fn write_atomic(path: &Path, data: &[u8]) {
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, data).is_ok() {
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::write(path, data);
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::write(path, data);
    }
}

pub fn save_tasks(inner: &Arc<Inner>) {
    let mut list = all_snapshots(inner);
    for s in list.iter_mut() {
        if matches!(s.status.as_str(), "downloading" | "connecting" | "merging" | "queued") {
            s.status = "paused".into();
            s.speed = 0;
        }
    }
    if let Ok(txt) = serde_json::to_string(&list) {
        write_atomic(&inner.data_dir.join("tasks.json"), txt.as_bytes());
    }
}

pub fn restore_tasks(inner: &Arc<Inner>) {
    let p = inner.data_dir.join("tasks.json");
    let Ok(txt) = std::fs::read_to_string(&p) else { return };
    let Ok(list) = serde_json::from_str::<Vec<Snapshot>>(&txt) else { return };
    let mut max_id = 0u64;
    for s in list {
        max_id = max_id.max(s.id);
        if s.kind == "http" {
            let done = s.status == "done";
            let filepath = Path::new(&s.dir).join(&s.filename);
            let file_exists = !s.filename.is_empty() && filepath.exists();
            let mut segs = s.segments.clone().unwrap_or_default();
            if !done {
                if file_exists && !segs.is_empty() && s.total > 0 {
                    for seg in segs.iter_mut() {
                        seg.cur = if seg.done && seg.end != u64::MAX {
                            seg.end.saturating_add(1)
                        } else {
                            seg.start
                        };
                    }
                } else {
                    segs.clear();
                }
            }
            let status = if done { ST_DONE } else { ST_PAUSED };
            let t = HttpTask {
                id: s.id,
                url: s.url,
                dir: s.dir,
                filename: Mutex::new(s.filename),
                filepath: Mutex::new(s.filepath),
                title: Mutex::new(s.title),
                headers: s.headers,
                connections: AtomicU32::new(s.connections.clamp(1, 64)),
                max_rate: s.max_rate,
                kind: "http",
                status: AtomicU8::new(status),
                error: Mutex::new(s.error),
                total: AtomicU64::new(s.total),
                speed: AtomicU64::new(0),
                segments: Mutex::new(segs),
                pause: AtomicBool::new(false),
                cancel: AtomicBool::new(false),
                abort: AtomicBool::new(false),
                active: AtomicBool::new(false),
                last_bytes: AtomicU64::new(0),
                last_tick: Mutex::new(Instant::now()),
            };
            inner.http.lock().unwrap().insert(s.id, Arc::new(t));
        } else {
            let kind: &'static str = match s.kind.as_str() {
                "hls" => "hls",
                "dash" => "dash",
                _ => "ytdlp",
            };
            let status = if s.status == "done" {
                ST_DONE
            } else if s.status == "error" {
                ST_ERROR
            } else {
                ST_PAUSED
            };
            let selector = if s.format_selector.trim().is_empty() {
                "bestvideo+bestaudio/bestvideo.mp4".to_string()
            } else {
                s.format_selector
            };
            let v = VideoTask {
                id: s.id,
                url: s.url,
                dir: s.dir,
                kind,
                selector,
                connections: s.connections.clamp(1, 64),
                max_rate: s.max_rate,
                headers: s.headers,
                title: Mutex::new(s.title),
                filename: Mutex::new(s.filename),
                filepath: Mutex::new(s.filepath),
                status: AtomicU8::new(status),
                error: Mutex::new(s.error),
                total: AtomicU64::new(s.total),
                downloaded: AtomicU64::new(s.downloaded),
                speed: AtomicU64::new(0),
                progress: AtomicU64::new((s.progress as f64).clamp(0.0, 1.0).to_bits()),
                pause: AtomicBool::new(false),
                cancel: AtomicBool::new(false),
                active: AtomicBool::new(false),
                pid: AtomicU32::new(0),
                last_bytes: AtomicU64::new(0),
                last_tick: Mutex::new(Instant::now()),
                last_line: Mutex::new(Instant::now() - Duration::from_secs(10)),
            };
            inner.video.lock().unwrap().insert(s.id, Arc::new(v));
        }
    }
    inner.next_id.store(max_id + 1, SeqCst);
}

// ============================ 定时刷新（速度 + task:update） ============================

pub fn spawn_ticker(inner: Arc<Inner>) {
    tauri::async_runtime::spawn(async move {
        let mut iv = tokio::time::interval(Duration::from_millis(500));
        loop {
            iv.tick().await;
            let now = Instant::now();
            let https: Vec<Arc<HttpTask>> = inner.http.lock().unwrap().values().cloned().collect();
            for t in https {
                let st = t.status.load(SeqCst);
                if (st == ST_CONNECTING || st == ST_DOWNLOADING) && t.active.load(SeqCst) {
                    let snap = t.snapshot();
                    let dl = snap.downloaded;
                    let last = t.last_bytes.swap(dl, SeqCst);
                    {
                        let mut lt = t.last_tick.lock().unwrap();
                        let dt = now.duration_since(*lt).as_secs_f64();
                        if dt > 0.05 {
                            let sp = (dl.saturating_sub(last) as f64 / dt) as u64;
                            t.speed.store(sp, SeqCst);
                            *lt = now;
                        }
                    }
                    emit_http(&inner, &t);
                }
            }
            let videos: Vec<Arc<VideoTask>> = inner.video.lock().unwrap().values().cloned().collect();
            for t in videos {
                if t.active.load(SeqCst) {
                    let stale = t.last_line.lock().unwrap().elapsed() > Duration::from_secs(3);
                    if stale {
                        t.speed.store(0, SeqCst);
                    }
                    emit_video(&inner, &t);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range_parsing() {
        assert_eq!(parse_cr_total("bytes 0-0/12345"), Some(12345));
        assert_eq!(parse_cr_total("bytes 0-0/*"), None);
        assert_eq!(parse_cr_start("bytes 100-199/12345"), Some(100));
        assert_eq!(parse_cr_total("garbage"), None);
    }

    #[test]
    fn content_disposition_prefers_star() {
        let cd = r#"attachment; filename="fallback.zip"; filename*=UTF-8''%E4%B8%AD%E6%96%87.zip"#;
        assert_eq!(parse_cd_filename(cd).unwrap(), "中文.zip");
        let cd2 = r#"attachment; filename="a b.txt""#;
        assert_eq!(parse_cd_filename(cd2).unwrap(), "a b.txt");
        assert!(parse_cd_filename("inline").is_none());
    }

    #[test]
    fn filename_priority() {
        // filename* 优先于 URL
        let name = pick_filename(Some(r#"attachment; filename="x.bin""#), "https://e.com/a/b/c.iso", None);
        assert_eq!(name, "x.bin");
        // URL 末段
        let name = pick_filename(None, "https://e.com/a/My%20File.pdf?x=1", None);
        assert_eq!(name, "My File.pdf");
        // MIME 后缀
        let name = pick_filename(None, "https://e.com/download?id=5", Some("application/pdf"));
        assert_eq!(name, "download.pdf");
        // 空
        let name = pick_filename(None, "https://e.com/", None);
        assert_eq!(name, "download");
    }

    #[test]
    fn sanitize_windows_names() {
        assert_eq!(sanitize_filename(r#"a<b>c:d"e/f\g|h?i*j"#), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(sanitize_filename("  name. . "), "name");
        assert_eq!(sanitize_filename("CON"), "_CON");
    }

    #[test]
    fn hf_detection() {
        assert!(is_hf("https://huggingface.co/foo/bar/resolve/main/x.bin"));
        assert!(is_hf("https://cdn-lfs.huggingface.co/x"));
        assert!(!is_hf("https://example.com/huggingface.co/x"));
    }
}