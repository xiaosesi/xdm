// XDM 多线程下载器 — Tauri 2 入口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod engine;
mod extension;
mod kernel;
mod model;
mod settings;
mod sniff_server;
mod stats;
mod update;
mod windows;
mod ytdlp;

use serde_json::Value;
use settings::Settings;
use stats::Stats;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, RwLock};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub const APP_NAME: &str = "XDM";
pub const APP_VERSION: &str = "5.0.3";
pub const DOMAIN: &str = "xdm.9tmk.com";
pub const UPDATE_URL: &str = "https://xdm.9tmk.com/update.json";
pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 XDM/5.0.3";
pub const SNIFF_PORT: u16 = 37651;

pub struct Inner {
    pub app: AppHandle,
    pub data_dir: PathBuf,
    pub settings: RwLock<Settings>,
    pub stats: Mutex<Stats>,
    pub http: Mutex<BTreeMap<u64, Arc<engine::HttpTask>>>,
    pub video: Mutex<BTreeMap<u64, Arc<engine::VideoTask>>>,
    pub next_id: AtomicU64,
    pub prefill: Mutex<HashMap<String, Value>>,
    pub kernel_lock: tokio::sync::Mutex<()>,
    pub update_lock: tokio::sync::Mutex<()>,
}

/// 数据目录固定为 `%APPDATA%\xdm`（与原版布局一致，不随 identifier 变化）。
fn data_dir_of() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("xdm");
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join(r"AppData\Roaming\xdm");
    }
    PathBuf::from(".xdm")
}

/// 开机自启：HKCU\Software\Microsoft\Windows\CurrentVersion\Run，值名 `XDM`。
pub fn apply_auto_launch(enabled: bool) {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let path = r"Software\Microsoft\Windows\CurrentVersion\Run";
        match hkcu.open_subkey_with_flags(path, KEY_SET_VALUE) {
            Ok(key) => {
                if enabled {
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = key.set_value("XDM", &format!("\"{}\"", exe.to_string_lossy()));
                    }
                } else {
                    let _ = key.delete_value("XDM");
                }
            }
            Err(e) => eprintln!("[auto-launch] 打开注册表 Run 键失败：{e}"),
        }
    }
    #[cfg(not(windows))]
    let _ = enabled;
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "tray_show", "显示主窗口", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "退出 XDM", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &quit_item])?;
    let mut builder = TrayIconBuilder::with_id("xdm-tray")
        .menu(&menu)
        .tooltip(APP_NAME)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray_show" => {
                if let Some(inner) = app.try_state::<Arc<Inner>>() {
                    windows::show_main(inner.inner());
                }
            }
            "tray_quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(inner) = app.try_state::<Arc<Inner>>() {
                    windows::show_main(inner.inner());
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(inner) = app.try_state::<Arc<Inner>>() {
                windows::show_main(inner.inner());
            }
        }))
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = data_dir_of();
            let _ = std::fs::create_dir_all(&data_dir);
            let settings = Settings::load(&data_dir);
            let stats = Stats::load(&data_dir);
            let inner = Arc::new(Inner {
                app: handle.clone(),
                data_dir,
                settings: RwLock::new(settings.clone()),
                stats: Mutex::new(stats),
                http: Mutex::new(BTreeMap::new()),
                video: Mutex::new(BTreeMap::new()),
                next_id: AtomicU64::new(1),
                prefill: Mutex::new(HashMap::new()),
                kernel_lock: tokio::sync::Mutex::new(()),
                update_lock: tokio::sync::Mutex::new(()),
            });
            app.manage(inner.clone());

            stats::on_launch(&inner);
            engine::restore_tasks(&inner);
            engine::spawn_ticker(inner.clone());
            sniff_server::spawn(inner.clone());
            update::spawn(inner.clone());
            build_tray(&handle)?;
            apply_auto_launch(settings.auto_launch);
            engine::dispatch(&inner);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // 主窗点关闭 → 收起到托盘；其它窗口照常销毁
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_quit,
            commands::app_version,
            commands::check_update,
            commands::update_skip,
            commands::open_url,
            commands::open_path,
            commands::clipboard_read,
            commands::clipboard_write,
            commands::choose_dir,
            commands::choose_save_as,
            commands::default_download_dir,
            commands::tasks_add,
            commands::download_add,
            commands::download_list,
            commands::download_pause,
            commands::download_resume,
            commands::download_remove,
            commands::tasks_remove_all,
            commands::is_ytdlp,
            commands::ytdlp_probe,
            commands::ytdlp_build_selector,
            commands::kernel_ready,
            commands::kernel_install,
            commands::kernel_update,
            commands::yt_cookies_status,
            commands::yt_cookies_import,
            commands::yt_cookies_import_text,
            commands::yt_cookies_clear,
            commands::settings_get,
            commands::settings_save,
            commands::win_new_download,
            commands::win_open_dialog,
            commands::win_open_progress,
            commands::win_open_quality,
            commands::win_open_settings,
            commands::win_take_prefill,
        ])
        .run(tauri::generate_context!())
        .expect("运行 XDM 失败");
}