//! 解析内核（yt-dlp / FFmpeg / FFprobe / Deno）安装与更新：只用 GitHub 官方源。
use crate::Inner;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

pub const YTDLP_ZIP: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_win.zip";
pub const YTDLP_SUMS: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
pub const FFMPEG_ZIP: &str =
    "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";
pub const DENO_ZIP: &str =
    "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ComponentInfo {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub installed_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct KernelInfo {
    #[serde(default)]
    pub ytdlp: Option<ComponentInfo>,
    #[serde(default)]
    pub ffmpeg: Option<ComponentInfo>,
    #[serde(default)]
    pub deno: Option<ComponentInfo>,
}

pub fn bin_dir(inner: &Inner) -> PathBuf {
    inner.data_dir.join("bin")
}
pub fn ytdlp_exe(inner: &Inner) -> PathBuf {
    bin_dir(inner).join("yt-dlp.exe")
}
pub fn ffmpeg_exe(inner: &Inner) -> PathBuf {
    bin_dir(inner).join("ffmpeg.exe")
}
pub fn ffprobe_exe(inner: &Inner) -> PathBuf {
    bin_dir(inner).join("ffprobe.exe")
}

/// bin\ 下 yt-dlp.exe、ffmpeg.exe 存在即就绪（ffprobe / deno 可选）。
pub fn ready(inner: &Inner) -> bool {
    ytdlp_exe(inner).exists() && ffmpeg_exe(inner).exists()
}

fn info_path(inner: &Inner) -> PathBuf {
    bin_dir(inner).join("kernel.json")
}

pub fn load_info(inner: &Inner) -> KernelInfo {
    std::fs::read_to_string(info_path(inner))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_info(inner: &Inner, info: &KernelInfo) {
    if let Ok(txt) = serde_json::to_string_pretty(info) {
        let _ = std::fs::write(info_path(inner), txt);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn emit(inner: &Inner, pct: f64, message: &str) {
    let _ = inner.app.emit(
        "kernel:progress",
        json!({ "pct": pct.clamp(0.0, 100.0), "message": message }),
    );
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let out = h.finalize();
    let mut s = String::with_capacity(64);
    for b in out {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// 在 SHA2-256SUMS 文本里按文件名找十六进制摘要。
pub fn find_sum_for(sums: &str, file_name: &str) -> Option<String> {
    for line in sums.lines() {
        let mut it = line.split_whitespace();
        let (Some(hash), Some(name)) = (it.next(), it.next()) else { continue };
        let name = name.trim_start_matches('*');
        if name == file_name || name.ends_with(&format!("/{file_name}")) {
            if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(hash.to_ascii_lowercase());
            }
        }
    }
    None
}

async fn fetch_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let resp = client
        .get(url)
        .header("User-Agent", crate::UA)
        .send()
        .await
        .map_err(|e| format!("请求失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    resp.text().await.map_err(|e| format!("读取失败：{e}"))
}

async fn download_bytes(
    client: &reqwest::Client,
    url: &str,
    inner: &Arc<Inner>,
    base: f64,
    span: f64,
    msg: &str,
) -> Result<Vec<u8>, String> {
    let resp = client
        .get(url)
        .header("User-Agent", crate::UA)
        .send()
        .await
        .map_err(|e| format!("下载失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("下载失败：HTTP {}", resp.status().as_u16()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut out: Vec<u8> = Vec::with_capacity(total.min(256 * 1024 * 1024) as usize);
    let mut stream = resp.bytes_stream();
    let mut last_pct = -10.0f64;
    let mut last_time = Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("下载中断：{e}"))?;
        out.extend_from_slice(&chunk);
        let frac = if total > 0 {
            (out.len() as f64 / total as f64).min(1.0)
        } else {
            0.0
        };
        let pct = base + span * frac;
        if pct - last_pct >= 1.0 || last_time.elapsed() > Duration::from_millis(400) {
            emit(inner, pct, msg);
            last_pct = pct;
            last_time = Instant::now();
        }
    }
    Ok(out)
}

/// 从 zip 字节流里找出文件名为 `name` 的成员，写到 `dest`（先写 .tmp 再替换）。
pub fn extract_member(zip_bytes: &[u8], name: &str, dest: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes))
        .map_err(|e| format!("解压失败：{e}"))?;
    let mut found: Option<usize> = None;
    for i in 0..zip.len() {
        let f = zip.by_index(i).map_err(|e| format!("解压失败：{e}"))?;
        let base = f.name().rsplit('/').next().unwrap_or("");
        if base.eq_ignore_ascii_case(name) {
            found = Some(i);
            break;
        }
    }
    let idx = found.ok_or_else(|| format!("压缩包里找不到 {name}"))?;
    let mut f = zip.by_index(idx).map_err(|e| format!("解压失败：{e}"))?;
    let tmp = dest.with_extension("exe.tmp");
    {
        let mut out = std::fs::File::create(&tmp).map_err(|e| format!("写盘失败：{e}"))?;
        std::io::copy(&mut f, &mut out).map_err(|e| format!("写盘失败：{e}"))?;
        let _ = out.sync_all();
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|e| format!("写盘失败：{e}"))?;
    Ok(())
}

/// 运行 `exe --version`（无控制台窗口）取首行。
fn run_version(exe: &Path, args: &[&str]) -> String {
    if !exe.exists() {
        return String::new();
    }
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string(),
        Err(_) => String::new(),
    }
}

pub fn ytdlp_version(inner: &Inner) -> String {
    run_version(&ytdlp_exe(inner), &["--version"])
}

async fn download_ytdlp(
    inner: &Arc<Inner>,
    client: &reqwest::Client,
    base: f64,
    span: f64,
) -> Result<ComponentInfo, String> {
    emit(inner, base, "正在下载 yt-dlp…");
    let bytes = download_bytes(client, YTDLP_ZIP, inner, base, span, "正在下载 yt-dlp…").await?;
    // 用官方 SHA2-256SUMS 校验 yt-dlp_win.zip；拿不到清单时保留记录哈希
    if let Ok(sums) = fetch_text(client, YTDLP_SUMS).await {
        if let Some(expect) = find_sum_for(&sums, "yt-dlp_win.zip") {
            let got = sha256_hex(&bytes);
            if got != expect {
                return Err(format!("yt-dlp 校验失败（期望 {expect}，实际 {got}）"));
            }
        }
    }
    emit(inner, base + span, "正在解压 yt-dlp…");
    let bin = bin_dir(inner);
    std::fs::create_dir_all(&bin).map_err(|e| format!("写盘失败：{e}"))?;
    extract_member(&bytes, "yt-dlp.exe", &bin.join("yt-dlp.exe"))?;
    let version = ytdlp_version(inner);
    Ok(ComponentInfo {
        version,
        url: YTDLP_ZIP.to_string(),
        sha256: sha256_hex(&bytes),
        installed_at: now_ms(),
    })
}

/// 安装全部缺失组件；失败返回错误字符串（前端显示“升级失败：…”）。
pub async fn install(inner: &Arc<Inner>) -> Result<(), String> {
    let app = inner.clone();
    let fut = async move {
        let _guard = app.kernel_lock.lock().await;
        let bin = bin_dir(&app);
        std::fs::create_dir_all(&bin).map_err(|e| format!("写盘失败：{e}"))?;
        let settings = app.settings.read().unwrap().clone();
        let client = crate::engine::build_client(&settings)?;
        let mut info = load_info(&app);

        if !ytdlp_exe(&app).exists() {
            let yt = download_ytdlp(&app, &client, 0.0, 30.0).await?;
            info.ytdlp = Some(yt);
            save_info(&app, &info);
        }
        if !ffmpeg_exe(&app).exists() || !ffprobe_exe(&app).exists() {
            emit(&app, 30.0, "正在下载 FFmpeg…");
            let bytes = download_bytes(&client, FFMPEG_ZIP, &app, 30.0, 55.0, "正在下载 FFmpeg…").await?;
            emit(&app, 85.0, "正在解压 FFmpeg…");
            extract_member(&bytes, "ffmpeg.exe", &bin.join("ffmpeg.exe"))?;
            extract_member(&bytes, "ffprobe.exe", &bin.join("ffprobe.exe"))?;
            let version = run_version(&ffmpeg_exe(&app), &["-version"]);
            info.ffmpeg = Some(ComponentInfo {
                version,
                url: FFMPEG_ZIP.to_string(),
                sha256: sha256_hex(&bytes),
                installed_at: now_ms(),
            });
            save_info(&app, &info);
        }
        if !bin.join("deno.exe").exists() {
            // Deno 为可选组件（YouTube 的 JS 挑战需要），失败不阻塞内核可用
            emit(&app, 88.0, "正在下载 Deno…");
            match download_bytes(&client, DENO_ZIP, &app, 88.0, 11.0, "正在下载 Deno…").await {
                Ok(bytes) => {
                    if extract_member(&bytes, "deno.exe", &bin.join("deno.exe")).is_ok() {
                        let version = run_version(&bin.join("deno.exe"), &["--version"]);
                        info.deno = Some(ComponentInfo {
                            version,
                            url: DENO_ZIP.to_string(),
                            sha256: sha256_hex(&bytes),
                            installed_at: now_ms(),
                        });
                        save_info(&app, &info);
                    }
                }
                Err(_) => {}
            }
        }
        emit(&app, 100.0, "内核已就绪");
        if !ready(&app) {
            return Err("安装后仍缺少 yt-dlp 或 ffmpeg".into());
        }
        Ok(())
    };
    fut.await
}

/// 只更新 yt-dlp，返回新版本号。
pub async fn update(inner: &Arc<Inner>) -> Result<String, String> {
    let app = inner.clone();
    let fut = async move {
        let _guard = app.kernel_lock.lock().await;
        let bin = bin_dir(&app);
        std::fs::create_dir_all(&bin).map_err(|e| format!("写盘失败：{e}"))?;
        let settings = app.settings.read().unwrap().clone();
        let client = crate::engine::build_client(&settings)?;
        let mut info = load_info(&app);
        emit(&app, 0.0, "正在下载 yt-dlp…");
        let yt = download_ytdlp(&app, &client, 0.0, 90.0).await?;
        let version = yt.version.clone();
        info.ytdlp = Some(yt);
        save_info(&app, &info);
        emit(&app, 100.0, "yt-dlp 更新完成");
        Ok(version)
    };
    fut.await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_lookup() {
        let sums = "aaaa  yt-dlp\nabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789 *yt-dlp_win.zip\nbbbb  yt-dlp_win.exe\n";
        assert_eq!(
            find_sum_for(sums, "yt-dlp_win.zip").unwrap(),
            "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
        );
        assert!(find_sum_for(sums, "yt-dlp_linux").is_none());
    }

    #[test]
    fn sha256_known() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn extract_from_zip() {
        // 构造一个只含 hello.txt 的 zip，验证解压（用 zip 的 writer）
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
            zw.start_file("dir/hello.txt", opts).unwrap();
            zw.write_all(b"hi").unwrap();
            zw.finish().unwrap();
        }
        let bytes = buf.into_inner();
        let dest = std::env::temp_dir().join("xdm_extract_test.txt");
        let _ = std::fs::remove_file(&dest);
        extract_member(&bytes, "hello.txt", &dest).unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "hi");
        let _ = std::fs::remove_file(&dest);
        assert!(extract_member(&bytes, "missing.txt", &dest).is_err());
    }
}