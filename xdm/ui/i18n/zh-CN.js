// 简体中文语言包
window.I18N = window.I18N || {};
window.I18N['zh-CN'] = {
  // 通用
  app_name: 'XDM',
  ok: '确定', cancel: '取消', save: '保存', close: '关闭', delete: '删除',
  yes: '是', no: '否', add: '添加', open: '打开',

  // 菜单栏
  menu_task: '任务(T)', menu_file: '文件(F)', menu_download: '下载(D)',
  menu_view: '查看(V)', menu_help: '帮助(H)',

  // 工具栏
  tb_add: '添加URL', tb_resume: '恢复', tb_pause: '暂停', tb_pauseAll: '全部暂停',
  tb_delete: '删除', tb_settings: '设置',
  tb_sniff: '嗅探',
  tb_openFolder: '打开文件夹',

  // 主界面表头
  col_name: '文件名', col_size: '大小', col_status: '状态', col_progress: '进度',
  col_speed: '速度', col_time: '剩余时间',

  // 分类
  cat_all: '所有下载', cat_downloading: '正在下载', cat_completed: '已完成',
  cat_video: '视频', cat_audio: '音乐', cat_program: '程序', cat_archive: '压缩包',
  cat_document: '文档', cat_other: '其它',
  side_types: '分类',
  side_category: '类别',

  // 状态
  st_downloading: '下载中', st_paused: '已暂停', st_completed: '已完成',
  st_error: '出错', st_queued: '排队中', st_connecting: '连接中',

  // 设置窗口
  settings_title: '设置',
  set_general: '常规', set_download: '下载', set_advanced: '高级',
  set_language: '界面语言',
  set_lang_hint: '切换语言后需重启软件生效',
  set_default_dir: '默认下载目录',
  set_connections: '默认线程数（1-64）',
  set_max_concurrent: '同时下载任务数',
  set_speed_limit: '全局限速（KB/s，0=不限）',
  set_show_progress: '开始下载时弹出进度窗口',
  set_ask_quality: '视频下载时弹出质量选择',
  set_hf_cap: 'HuggingFace 线程上限（防限流，0=不限）',
  set_hf_token: 'HuggingFace Token（可选）',
  set_restart_hint: '语言更改将在重启后生效',

  // 关于
  about_title: '关于 XDM',
  about_desc: '多线程下载器',
  about_detail: '支持 HTTP 分段加速、HLS/DASH 视频流、浏览器嗅探\n最高 64 线程',

  pg_tab_status: "下载状态",
  pg_tab_speed: "速度限制",
  pg_status: "下载状态",
  pg_size: "文件大小",
  pg_done: "已经下载",
  pg_speed: "传输速度",
  pg_eta: "剩余时间",
  pg_resume: "能否续传",
  pg_hide: "<< 隐藏细节",
  pg_show: ">> 显示细节",
  pg_pause: "暂停",
  pg_resume_btn: "继续",
  pg_cancel: "取消",
  pg_info: "信息",
  pg_col_done: "已经下载",

  // 帮助菜单
  help_about: '关于 XDM',
};