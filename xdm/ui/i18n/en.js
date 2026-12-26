// English language pack
window.I18N = window.I18N || {};
window.I18N['en'] = {
  // Common
  app_name: 'XDM',
  ok: 'OK', cancel: 'Cancel', save: 'Save', close: 'Close', delete: 'Delete',
  yes: 'Yes', no: 'No', add: 'Add', open: 'Open',

  // Menu bar
  menu_task: 'Task(T)', menu_file: 'File(F)', menu_download: 'Download(D)',
  menu_view: 'View(V)', menu_help: 'Help(H)',

  // Toolbar
  tb_add: 'Add URL', tb_resume: 'Resume', tb_pause: 'Pause', tb_pauseAll: 'Pause All',
  tb_delete: 'Delete', tb_settings: 'Settings',
  tb_sniff: 'Capture',
  tb_openFolder: 'Open Folder',

  // Main table headers
  col_name: 'File Name', col_size: 'Size', col_status: 'Status', col_progress: 'Progress',
  col_speed: 'Speed', col_time: 'Time Left',

  // Categories
  cat_all: 'All Downloads', cat_downloading: 'Downloading', cat_completed: 'Completed',
  cat_video: 'Video', cat_audio: 'Music', cat_program: 'Programs', cat_archive: 'Archives',
  cat_document: 'Documents', cat_other: 'Other',
  side_types: 'Types',
  side_category: 'Categories',

  // Status
  st_downloading: 'Downloading', st_paused: 'Paused', st_completed: 'Completed',
  st_error: 'Error', st_queued: 'Queued', st_connecting: 'Connecting',

  // Settings window
  settings_title: 'Settings',
  set_general: 'General', set_download: 'Download', set_advanced: 'Advanced',
  set_language: 'Language',
  set_lang_hint: 'Restart required after changing language',
  set_default_dir: 'Default download folder',
  set_connections: 'Default threads (1-64)',
  set_max_concurrent: 'Max concurrent downloads',
  set_speed_limit: 'Global speed limit (KB/s, 0=unlimited)',
  set_show_progress: 'Show progress window when download starts',
  set_ask_quality: 'Ask video quality before download',
  set_hf_cap: 'HuggingFace thread cap (anti rate-limit, 0=none)',
  set_hf_token: 'HuggingFace Token (optional)',
  set_restart_hint: 'Language change takes effect after restart',

  // About
  about_title: 'About XDM',
  about_desc: 'Multi-threaded download manager',
  about_detail: 'Supports HTTP segmented acceleration, HLS/DASH streams, browser capture\nUp to 64 threads',

  pg_tab_status: "Status",
  pg_tab_speed: "Speed Limit",
  pg_status: "Status",
  pg_size: "File Size",
  pg_done: "Downloaded",
  pg_speed: "Speed",
  pg_eta: "Time Left",
  pg_resume: "Resumable",
  pg_hide: "<< Hide Details",
  pg_show: ">> Show Details",
  pg_pause: "Pause",
  pg_resume_btn: "Resume",
  pg_cancel: "Cancel",
  pg_info: "Info",
  pg_col_done: "Downloaded",

  // Help menu
  help_about: 'About XDM',
};