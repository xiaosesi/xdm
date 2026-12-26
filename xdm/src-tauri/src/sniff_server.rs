//! 本地嗅探接收服务：127.0.0.1:37651（POST /sniff、GET /ping、CORS *）。
use crate::Inner;
use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::Emitter;

#[derive(Deserialize)]
struct SniffItem {
    url: String,
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    headers: Option<HashMap<String, String>>,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Deserialize)]
struct SniffBody {
    items: Vec<SniffItem>,
}

fn with_cors(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("content-type"),
    );
    h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("86400"));
    resp
}

async fn ping() -> Response {
    with_cors(Json(json!({ "name": crate::APP_NAME, "version": crate::APP_VERSION })).into_response())
}

async fn preflight() -> Response {
    with_cors(StatusCode::NO_CONTENT.into_response())
}

async fn sniff(
    State(inner): State<Arc<Inner>>,
    body: Result<Json<SniffBody>, JsonRejection>,
) -> Response {
    let Ok(Json(b)) = body else {
        return with_cors((StatusCode::BAD_REQUEST, Json(json!({ "ok": false }))).into_response());
    };
    let mut items: Vec<Value> = Vec::new();
    for it in b.items {
        let url = it.url.trim().to_string();
        if url.is_empty() {
            continue;
        }
        let kind = match it.kind.as_deref() {
            Some("hls") => "hls",
            Some("dash") => "dash",
            Some("ytdlp") => "ytdlp",
            _ => {
                if crate::ytdlp::is_video_url(&url) {
                    "ytdlp"
                } else {
                    "http"
                }
            }
        };
        items.push(json!({
            "url": url,
            "filename": it.filename,
            "kind": kind,
            "headers": it.headers,
            "size": it.size,
        }));
    }
    if items.is_empty() {
        return with_cors((StatusCode::BAD_REQUEST, Json(json!({ "ok": false }))).into_response());
    }
    for it in &items {
        // 视频站链接（YouTube 等 yt-dlp 类）单独发 sniff:ytdlp → 主窗走清晰度选择；
        // hls / dash 流保持走 sniff:incoming（预填「下载文件信息」窗口，带类型徽标）。
        if it["kind"].as_str() == Some("ytdlp") {
            let _ = inner.app.emit(
                "sniff:ytdlp",
                json!({ "url": it["url"], "title": Value::Null, "headers": it["headers"] }),
            );
        }
    }
    let _ = inner.app.emit("sniff:incoming", json!({ "items": items }));
    with_cors(Json(json!({ "ok": true })).into_response())
}

/// 启动监听；端口占用只记日志不中断启动。
/// 端口默认 37651（与原版一致）；可用环境变量 `XDM_SNIFF_PORT` 临时改口（同机并存/测试用）。
pub fn spawn(inner: Arc<Inner>) {
    tauri::async_runtime::spawn(async move {
        let port: u16 = std::env::var("XDM_SNIFF_PORT")
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
            .filter(|p| *p > 0)
            .unwrap_or(crate::SNIFF_PORT);
        let app = Router::new()
            .route("/sniff", post(sniff).options(preflight))
            .route("/ping", get(ping).options(preflight))
            .with_state(inner);
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                println!("[sniff] 本地服务已启动 127.0.0.1:{port}");
                if let Err(e) = axum::serve(listener, app).await {
                    eprintln!("[sniff] 本地服务异常退出：{e}");
                }
            }
            Err(e) => {
                eprintln!("[sniff] 绑定 127.0.0.1:{port} 失败：{e}（可能已有实例在运行）");
            }
        }
    });
}