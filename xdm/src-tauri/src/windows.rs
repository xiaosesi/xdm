//! 窗口管理：创建 / 复用子窗口、prefill 投递、托盘显示主窗。
use crate::Inner;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub fn show_main(inner: &Arc<Inner>) {
    if let Some(w) = inner.app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn set_prefill(inner: &Arc<Inner>, label: &str, payload: Value) {
    inner
        .prefill
        .lock()
        .unwrap()
        .insert(label.to_string(), payload);
}

fn build(
    inner: &Arc<Inner>,
    label: &str,
    url: &str,
    title: &str,
    width: f64,
    height: f64,
) -> Result<WebviewWindow, String> {
    WebviewWindowBuilder::new(&inner.app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(width, height)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .center()
        .build()
        .map_err(|e| format!("创建窗口 {label} 失败：{e}"))
}

fn focus(w: &WebviewWindow) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

/// 新建下载窗口（label = newdownload）。已开窗时更新 prefill 并推送 `prefill` 事件。
pub fn open_new_download(inner: &Arc<Inner>, prefill: Value) -> Result<(), String> {
    let p = if prefill.is_null() { json!({}) } else { prefill };
    set_prefill(inner, "newdownload", p.clone());
    if let Some(w) = inner.app.get_webview_window("newdownload") {
        focus(&w);
        let _ = inner.app.emit_to("newdownload", "prefill", p);
        return Ok(());
    }
    build(inner, "newdownload", "renderer/newdownload.html", "下载文件信息", 640.0, 600.0)?;
    Ok(())
}

/// 画质选择窗口（label = quality）。已开窗时更新 prefill 并推送 `quality:load`。
pub fn open_quality(inner: &Arc<Inner>, prefill: Value) -> Result<(), String> {
    let p = if prefill.is_null() { json!({}) } else { prefill };
    set_prefill(inner, "quality", p.clone());
    if let Some(w) = inner.app.get_webview_window("quality") {
        focus(&w);
        let _ = inner.app.emit_to("quality", "quality:load", p);
        return Ok(());
    }
    build(inner, "quality", "renderer/quality.html", "选择视频质量", 900.0, 700.0)?;
    Ok(())
}

/// 进度窗口（label = progress-<taskId>）。已开窗时更新 prefill 并推送 `progress:init`。
pub fn open_progress(inner: &Arc<Inner>, task_id: u64, snap: Option<crate::model::Snapshot>) -> Result<(), String> {
    let label = format!("progress-{task_id}");
    let p = json!({ "taskId": task_id, "snap": snap });
    set_prefill(inner, &label, p.clone());
    if let Some(w) = inner.app.get_webview_window(&label) {
        focus(&w);
        let _ = inner.app.emit_to(label.as_str(), "progress:init", p);
        return Ok(());
    }
    build(inner, &label, "renderer/progress.html", "下载进度", 860.0, 640.0)?;
    Ok(())
}

/// 通用对话框（label = dialog）。已开窗时更新 prefill 并让页面重载后重新取。
pub fn open_dialog(inner: &Arc<Inner>, kind: &str, data: Value) -> Result<(), String> {
    let p = json!({ "kind": kind, "data": data });
    set_prefill(inner, "dialog", p);
    if let Some(w) = inner.app.get_webview_window("dialog") {
        focus(&w);
        let _ = w.eval("window.location.reload()");
        return Ok(());
    }
    build(inner, "dialog", "renderer/dialog.html", crate::APP_NAME, 520.0, 440.0)?;
    Ok(())
}

/// 设置窗口（label = settings，单例）。
pub fn open_settings(inner: &Arc<Inner>) -> Result<(), String> {
    if let Some(w) = inner.app.get_webview_window("settings") {
        focus(&w);
        let s = inner.settings.read().unwrap().clone();
        let _ = inner.app.emit_to("settings", "settings:load", s);
        return Ok(());
    }
    build(inner, "settings", "renderer/settings.html", "选项", 780.0, 660.0)?;
    Ok(())
}

/// 关闭通用对话框（例如 update_skip 后）。
pub fn close_dialog(inner: &Arc<Inner>) {
    if let Some(w) = inner.app.get_webview_window("dialog") {
        let _ = w.close();
    }
}

/// 取走并清空某窗口的 prefill。
pub fn take_prefill(inner: &Arc<Inner>, label: &str) -> Option<Value> {
    inner.prefill.lock().unwrap().remove(label)
}