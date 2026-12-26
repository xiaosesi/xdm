// 繁體中文語言包（台灣用詞）
window.I18N = window.I18N || {};
window.I18N['zh-TW'] = {
  // 通用
  app_name: 'XDM',
  ok: '確定', cancel: '取消', save: '儲存', close: '關閉', delete: '刪除',
  yes: '是', no: '否', add: '新增', open: '開啟',

  // 選單列
  menu_task: '工作(T)', menu_file: '檔案(F)', menu_download: '下載(D)',
  menu_view: '檢視(V)', menu_help: '說明(H)',

  // 工具列
  tb_add: '新增網址', tb_resume: '繼續', tb_pause: '暫停', tb_pauseAll: '全部暫停',
  tb_delete: '刪除', tb_settings: '設定',
  tb_sniff: '嗅探',
  tb_openFolder: '開啟資料夾',

  // 主介面表頭
  col_name: '檔案名稱', col_size: '大小', col_status: '狀態', col_progress: '進度',
  col_speed: '速度', col_time: '剩餘時間',

  // 分類
  cat_all: '所有下載', cat_downloading: '正在下載', cat_completed: '已完成',
  cat_video: '影片', cat_audio: '音樂', cat_program: '程式', cat_archive: '壓縮檔',
  cat_document: '文件', cat_other: '其他',
  side_types: '分類',
  side_category: '類別',

  // 狀態
  st_downloading: '下載中', st_paused: '已暫停', st_completed: '已完成',
  st_error: '發生錯誤', st_queued: '排隊中', st_connecting: '連線中',

  // 設定視窗
  settings_title: '設定',
  set_general: '一般', set_download: '下載', set_advanced: '進階',
  set_language: '介面語言',
  set_lang_hint: '切換語言後需重新啟動軟體才會生效',
  set_default_dir: '預設下載目錄',
  set_connections: '預設執行緒數（1-64）',
  set_max_concurrent: '同時下載工作數',
  set_speed_limit: '全域限速（KB/s，0=不限）',
  set_show_progress: '開始下載時彈出進度視窗',
  set_ask_quality: '下載影片時彈出品質選擇',
  set_hf_cap: 'HuggingFace 執行緒上限（防限流，0=不限）',
  set_hf_token: 'HuggingFace Token（選填）',
  set_restart_hint: '語言變更將在重新啟動後生效',

  // 關於
  about_title: '關於 XDM',
  about_desc: '多執行緒下載器',
  about_detail: '支援 HTTP 分段加速、HLS/DASH 影片串流、瀏覽器嗅探\n最高 64 執行緒',

  pg_tab_status: "下載狀態",
  pg_tab_speed: "速度限制",
  pg_status: "下載狀態",
  pg_size: "檔案大小",
  pg_done: "已下載",
  pg_speed: "傳輸速度",
  pg_eta: "剩餘時間",
  pg_resume: "能否續傳",
  pg_hide: "<< 隱藏詳細",
  pg_show: ">> 顯示詳細",
  pg_pause: "暫停",
  pg_resume_btn: "繼續",
  pg_cancel: "取消",
  pg_info: "資訊",
  pg_col_done: "已下載",

  // 說明選單
  help_about: '關於 XDM',
};