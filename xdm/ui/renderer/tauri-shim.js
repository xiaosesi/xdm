// window.api 兼容垫片 —— 把 Electron preload.js 的接口在 Tauri 上原样实现，
// 使现有 renderer.js / index.html 几乎零改动即可复用。
(function () {
  const T = window.__TAURI__;
  const invoke = T.core.invoke;
  const event = T.event;
  const cur = T.window.getCurrentWindow();
  const on = (name, cb) => { event.listen(name, (e) => cb(e.payload)); };

  window.api = {
    // 窗口控制（自定义标题栏）
    winMinimize: () => cur.minimize(),
    winMaximize: () => cur.toggleMaximize(),
    winClose: () => cur.close(),
    winIsMaximized: () => cur.isMaximized(),

    // 任务
    list: () => invoke('download_list'),
    add: (opts) =>
      invoke('tasks_add', { opts }).catch((e) => {
        alert('添加下载失败：' + e);
        return null;
      }),
    pause: (id) => invoke('download_pause', { id }),
    resume: (id) => invoke('download_resume', { id }),
    remove: (id, del) => invoke('download_remove', { id, deleteFile: !!del }),
    removeAll: (del) => invoke('tasks_remove_all', { deleteFile: !!del }),
    chooseDir: () => invoke('choose_dir'),
    chooseSaveAs: (name) => invoke('choose_save_as', { name }),
    defaultDir: () => invoke('default_download_dir'),
    openFolder: (dir) => invoke('open_path', { path: dir }),
    openFile: (fp) => invoke('open_path', { path: fp }),

    // yt-dlp
    ytdlpIsVideo: (url) => invoke('is_ytdlp', { url }),
    // 与 Electron 版返回结构一致：{ ok, info } / { ok:false, error }
    ytdlpProbe: (url, headers) =>
      invoke('ytdlp_probe', { url, headers: headers || null })
        .then((info) => ({ ok: true, info }))
        .catch((e) => ({ ok: false, error: String(e) })),
    ytdlpBuildSelector: (choice) => invoke('ytdlp_build_selector', { choice: choice || 'best' }),
    openQuality: (prefill) => invoke('win_open_quality', { prefill: prefill || {} }).catch(() => {}),

    // 解析内核（yt-dlp/ffmpeg）
    kernelReady: () => invoke('kernel_ready'),
    kernelInstall: () => invoke('kernel_install'),
    kernelUpdate: () => invoke('kernel_update'),
    onKernelProgress: (cb) => on('kernel:progress', cb),
    appVersion: () => T.app.getVersion(),
    qualityClose: () => cur.close(),
    onQualityLoad: (cb) => {
      invoke('win_take_prefill')
        .then((data) => { if (data) setTimeout(() => cb(data), 0); })
        .catch(() => {});
      on('quality:load', cb);
    },

    // 设置
    getSettings: () => invoke('settings_get'),
    saveSettings: (s) => invoke('settings_save', { settings: s }),
    settingsChooseDir: () => invoke('choose_dir'),
    ytCookiesStatus: () => invoke('yt_cookies_status').catch(() => ({ saved: false, updatedAt: 0 })),
    ytCookiesClear: () => invoke('yt_cookies_clear'),
    ytCookiesImport: () => invoke('yt_cookies_import'),
    ytCookiesImportText: (text) => invoke('yt_cookies_import_text', { text: String(text || '') }),
    openSettings: () => invoke('win_open_settings'),
    settingsClose: () => cur.close(),
    onSettingsLoad: (cb) => on('settings:load', cb),
    onSettingsChanged: (cb) => on('settings:changed', cb),
    onMenu: (cb) => on('menu', cb),
    clipboardRead: () => invoke('clipboard_read').catch(() => ''),
    clipboardWrite: (text) => invoke('clipboard_write', { text: String(text || '') }).catch(() => false),
    quit: () => invoke('app_quit'),
    updateSkip: (version) => invoke('update_skip', { version }),

    // 窗口相关：「下载文件信息」独立窗口；万一开窗失败则退回主窗口内联对话框
    newDownload: (prefill) =>
      invoke('win_new_download', { prefill: prefill || {} }).catch(() => {
        if (window.openAdd) window.openAdd(prefill || {});
      }),
    openProgress: (taskId) => {
      if (taskId == null) return Promise.resolve();
      return invoke('win_open_progress', { taskId: Number(taskId) }).catch(() => {});
    },
    closeSelf: () => cur.close(),
    whoami: () => Promise.resolve(cur.label),

    // 外部链接 / 关于 / 内核更新 / 安装浏览器插件 / 预填数据
    openExternal: (url) => invoke('open_url', { url }),
    updateCore: () => invoke('win_open_dialog', { kind: 'core' }).catch(() => {}),
    showAbout: () => invoke('win_open_dialog', { kind: 'about' }).catch(() => {}),
    showExtension: () => invoke('win_open_dialog', { kind: 'extension' }).catch(() => {}),
    takePrefill: () => invoke('win_take_prefill').catch(() => null),

    // 事件
    onTaskUpdate: (cb) => on('task:update', cb),
    onTaskInfo: (cb) => on('task:info', cb),
    onTaskLog: (cb) => on('task:log', cb),
    onTaskRemove: (cb) => on('task:remove', cb),
    onSniff: (cb) => on('sniff:incoming', cb),
    onSniffYtdlp: (cb) => on('sniff:ytdlp', cb),
    onPrefill: (cb) => {
      // 窗口加载后向后端取走本窗口的初始数据
      invoke('win_take_prefill')
        .then((data) => { if (data) setTimeout(() => cb(data), 0); })
        .catch(() => {});
      on('prefill', cb);
    },
    onProgressInit: (cb) => {
      // 进度窗口加载后取走 {taskId, snap}
      invoke('win_take_prefill')
        .then((data) => { if (data) setTimeout(() => cb(data), 0); })
        .catch(() => {});
      on('progress:init', cb);
    },
  };
})();
