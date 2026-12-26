'use strict';
const tasks = new Map();
let selectedId = null;
let currentCat = 'all';
const checkedIds = new Set(); // multi-select for bulk actions

const $ = (s) => document.querySelector(s);
const taskBody = $('#taskBody');

// ---- bulk selection ----
function visibleTasks() {
  return [...tasks.values()].filter((t) => matchCat(t));
}
function updateBulkBar() {
  // drop checks for tasks that no longer exist
  for (const id of [...checkedIds]) if (!tasks.has(id)) checkedIds.delete(id);
  const bar = $('#bulkBar');
  const n = checkedIds.size;
  if (bar) bar.style.display = n > 0 ? 'flex' : 'none';
  if (n > 0) $('#bulkCount').textContent = `已选 ${n} 项`;
  // sync header checkbox state
  const vis = visibleTasks();
  const sa = $('#selectAll');
  if (sa) {
    const allChecked = vis.length > 0 && vis.every((t) => checkedIds.has(t.id));
    sa.checked = allChecked;
    sa.indeterminate = !allChecked && vis.some((t) => checkedIds.has(t.id));
  }
}
// ---- right-click context menu on task rows ----
const ctxMenu = () => $('#ctxMenu');
function hideCtx() { const m = ctxMenu(); if (m) m.style.display = 'none'; }

// Decide what the menu acts on: the checked set if the right-clicked row is
// part of it, otherwise just that single row.
function ctxTargets(id) {
  if (checkedIds.size > 1 && checkedIds.has(id)) return [...checkedIds];
  return [id];
}

function buildCtxItems(ids) {
  const ts = ids.map((i) => tasks.get(i)).filter(Boolean);
  if (!ts.length) return [];
  const multi = ts.length > 1;
  const canResume = ts.some((t) => ['paused', 'error', 'queued'].includes(t.status));
  const canPause = ts.some((t) => ['downloading', 'connecting', 'queued', 'merging'].includes(t.status));
  const allDone = ts.every((t) => t.status === 'done');
  const one = ts.length === 1 ? ts[0] : null;
  const n = multi ? `(${ts.length} 项)` : '';

  const items = [];
  items.push({
    label: `开始/继续下载 ${n}`.trim(), disabled: !canResume,
    act: () => ids.forEach((i) => window.api.resume(i)),
  });
  items.push({
    label: `暂停 ${n}`.trim(), disabled: !canPause,
    act: () => ids.forEach((i) => window.api.pause(i)),
  });
  items.push({ sep: true });
  if (one) {
    items.push({
      label: '打开文件', disabled: one.status !== 'done',
      act: () => window.api.openFile(one.dir + '/' + one.filename),
    });
    items.push({ label: '打开所在文件夹', act: () => window.api.openFolder(one.dir) });
    items.push({
      label: '查看进度窗口', disabled: one.status === 'done',
      act: () => window.api.openProgress(one.id),
    });
    items.push({ sep: true });
    items.push({ label: '复制下载地址', act: () => navigator.clipboard.writeText(one.url || '') });
    items.push({ sep: true });
  }
  items.push({
    label: `从列表移除 ${n}`.trim(),
    act: () => { ids.forEach((i) => window.api.remove(i, false)); checkedIds.clear(); },
  });
  items.push({
    label: `删除文件 ${n}`.trim(), danger: true,
    act: () => {
      if (!confirm(`确定删除${multi ? ` ${ts.length} 个任务的` : ''}已下载文件？此操作不可恢复。`)) return;
      ids.forEach((i) => window.api.remove(i, true));
      checkedIds.clear();
    },
  });
  items.push({ sep: true });
  items.push({
    label: '清空已完成', disabled: ![...tasks.values()].some((t) => t.status === 'done'),
    act: () => $('#bulkClear').click(),
  });
  return items;
}

function showCtx(x, y, ids) {
  const m = ctxMenu();
  const items = buildCtxItems(ids);
  if (!items.length) return;
  m.innerHTML = '';
  for (const it of items) {
    if (it.sep) { const d = document.createElement('div'); d.className = 'sep'; m.appendChild(d); continue; }
    const d = document.createElement('div');
    d.className = 'mi' + (it.disabled ? ' disabled' : '') + (it.danger ? ' danger' : '');
    d.textContent = it.label;
    if (!it.disabled) d.onclick = () => { hideCtx(); it.act(); };
    m.appendChild(d);
  }
  // Measure offscreen, then clamp inside the viewport. Coordinates are
  // sanitized: a NaN/undefined x or y would otherwise leave the menu parked
  // at -9999px (invisible) instead of next to the cursor.
  m.style.display = 'block';
  m.style.visibility = 'hidden';
  m.style.left = '-9999px';
  m.style.top = '0px';
  const r = m.getBoundingClientRect();
  const px = Number.isFinite(x) ? x : 0;
  const py = Number.isFinite(y) ? y : 0;
  const left = Math.max(0, Math.min(px, window.innerWidth - r.width - 4));
  const top = Math.max(0, Math.min(py, window.innerHeight - r.height - 4));
  m.style.left = left + 'px';
  m.style.top = top + 'px';
  m.style.visibility = 'visible';
}

// Only a left-click outside the menu closes it. Listening to every 'click'
// caught the same right-click that opened the menu and hid it immediately.
document.addEventListener('mousedown', (e) => {
  if (e.button === 2) return;              // right-click is handled by oncontextmenu
  if (e.target.closest('#ctxMenu')) return; // let menu item clicks through
  hideCtx();
});
document.addEventListener('contextmenu', (e) => {
  if (!e.target.closest('#taskBody tr')) hideCtx();
});
window.addEventListener('blur', hideCtx);
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') hideCtx(); });

function setupBulkActions() {
  $('#selectAll').onclick = (e) => {
    const vis = visibleTasks();
    const allChecked = vis.length > 0 && vis.every((t) => checkedIds.has(t.id));
    if (allChecked) { for (const t of vis) checkedIds.delete(t.id); }
    else { for (const t of vis) checkedIds.add(t.id); }
    render();
  };
  $('#bulkResume').onclick = () => { for (const id of checkedIds) window.api.resume(id); };
  $('#bulkPause').onclick = () => { for (const id of checkedIds) window.api.pause(id); };
  $('#bulkDelete').onclick = () => {
    if (!checkedIds.size) return;
    const del = confirm(`删除选中的 ${checkedIds.size} 个任务？\n\n确定=同时删除已下载文件\n取消=仅从列表移除`);
    // rows are dropped by the 'task:remove' event, not locally (avoids the race)
    for (const id of [...checkedIds]) window.api.remove(id, del);
    checkedIds.clear(); updateBulkBar();
  };
  $('#bulkClear').onclick = () => {
    // remove all completed tasks (whether checked or not)
    const done = [...tasks.values()].filter((t) => t.status === 'done');
    if (!done.length) { alert('没有已完成的任务'); return; }
    if (!confirm(`从列表清除 ${done.length} 个已完成任务？（不删除文件）`)) return;
    for (const t of done) window.api.remove(t.id, false);
    checkedIds.clear(); updateBulkBar();
  };
  $('#bulkCancelSel').onclick = () => { checkedIds.clear(); render(); };
}

function fmtSize(b) {
  if (b == null) return '—';
  const u = ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0; let n = b;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return n.toFixed(n >= 100 || i === 0 ? 0 : 1) + ' ' + u[i];
}
function fmtSpeed(b) { return b > 0 ? fmtSize(b) + '/s' : ''; }
function fmtStreamSize(t) {
  // For HLS/DASH, total is segment count; show downloaded bytes if known
  if (t.bytes) return fmtSize(t.bytes);
  if (t.total) return t.downloaded + '/' + t.total + ' 段';
  return '—';
}
function fmtEta(t) {
  if (t == null || t <= 0 || !isFinite(t)) return '';
  const h = Math.floor(t / 3600), m = Math.floor((t % 3600) / 60), s = Math.floor(t % 60);
  return (h ? h + ':' : '') + String(m).padStart(2, '0') + ':' + String(s).padStart(2, '0');
}
const STATUS_TEXT = { queued: '排队中', connecting: '连接中', downloading: '接收数据', paused: '已暂停', done: '完成', error: '错误', merging: '合并中' };

function categoryOf(name) {
  const ext = (name.split('.').pop() || '').toLowerCase();
  if (['mp4', 'mkv', 'avi', 'mov', 'flv', 'webm', 'ts', 'm4v'].includes(ext)) return 'video';
  if (['mp3', 'flac', 'wav', 'aac', 'm4a', 'ogg'].includes(ext)) return 'music';
  if (['exe', 'msi', 'dmg', 'apk', 'deb', 'rpm', 'appimage'].includes(ext)) return 'program';
  if (['zip', 'rar', '7z', 'tar', 'gz', 'xz', 'bz2'].includes(ext)) return 'archive';
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'epub'].includes(ext)) return 'document';
  return 'other';
}
function typeIcon(cat) {
  return { video: '🎬', music: '♪', program: '▣', archive: '🗜', document: '📄', other: '🌐' }[cat] || '🌐';
}

function matchCat(t) {
  if (currentCat === 'all') return true;
  if (currentCat === 'downloading') return ['downloading', 'connecting', 'queued', 'paused'].includes(t.status);
  if (currentCat === 'done') return t.status === 'done';
  return categoryOf(t.filename || '') === currentCat;
}

function render() {
  taskBody.innerHTML = '';
  let shown = 0, totalSpeed = 0;
  for (const t of tasks.values()) {
    if (t.status === 'downloading') totalSpeed += t.speed || 0;
    if (!matchCat(t)) continue;
    shown++;
    const cat = categoryOf(t.filename || '');
    const pct = Math.round(Math.max(0, Math.min(1, t.progress || 0)) * 100);
    const eta = t.status === 'downloading' && t.speed > 0 && t.total
      ? (t.total - t.downloaded) / t.speed : null;
    const tr = document.createElement('tr');
    if (t.id === selectedId) tr.className = 'selected';
    tr.dataset.id = t.id;
    const stCls = 'st-' + t.status;
    const kindBadge = t.kind === 'hls' ? '<span class="type-badge type-hls">HLS</span>'
      : t.kind === 'dash' ? '<span class="type-badge type-dash">DASH</span>' : '';
    const checked = checkedIds.has(t.id) ? 'checked' : '';
    tr.innerHTML = `
      <td class="cbcol"><input type="checkbox" class="rowcb" data-id="${t.id}" ${checked}></td>
      <td class="ftype-ic">${typeIcon(cat)}</td>
      <td title="${t.filename || ''}">${t.filename || '(获取中...)'}${kindBadge}</td>
      <td>${t.kind === 'hls' || t.kind === 'dash' ? fmtStreamSize(t) : fmtSize(t.total)}</td>
      <td class="${stCls}" title="${t.status === 'error' && t.error ? t.error.replace(/"/g, '&quot;') : ''}">${STATUS_TEXT[t.status] || t.status}${t.status === 'error' ? ' ⚠' : ''}</td>
      <td><div class="pbar"><i style="width:${pct}%"></i><b>${t.status === 'done' ? '100%' : pct + '%'}</b></div></td>
      <td>${fmtSpeed(t.speed || 0)}</td>
      <td>${fmtEta(eta)}</td>`;
    tr.querySelector('.rowcb').onclick = (e) => {
      e.stopPropagation();
      if (e.target.checked) checkedIds.add(t.id); else checkedIds.delete(t.id);
      updateBulkBar();
    };
    tr.onclick = () => { selectedId = t.id; render(); updateToolbar(); };
    tr.ondblclick = () => {
      if (t.status === 'done') window.api.openFile(t.dir + '/' + t.filename);
      else window.api.openProgress(t.id);
    };
    tr.oncontextmenu = (e) => {
      e.preventDefault();
      // Stop here: the document-level contextmenu listener would otherwise
      // treat this as a click-outside and hide the menu we're about to show.
      e.stopPropagation();
      const ids = ctxTargets(t.id);
      // Highlight the row without a full render() — rebuilding rows here would
      // destroy this very element mid-event.
      if (!(checkedIds.size > 1 && checkedIds.has(t.id))) {
        selectedId = t.id;
        [...taskBody.children].forEach((row) => row.classList.remove('selected'));
        tr.classList.add('selected');
        updateToolbar();
      }
      showCtx(e.clientX, e.clientY, ids);
    };
    taskBody.appendChild(tr);
  }
  $('#emptyHint').style.display = shown ? 'none' : 'block';
  $('#statTotal').textContent = tasks.size + ' 个任务';
  $('#statSpeed').textContent = '总速度: ' + (fmtSpeed(totalSpeed) || '0 B/s');
  updateBulkBar();
}

function updateToolbar() {
  const t = tasks.get(selectedId);
  const has = !!t;
  $('#btnResume').disabled = !(t && (t.status === 'paused' || t.status === 'error'));
  $('#btnPause').disabled = !(t && ['downloading', 'connecting', 'queued'].includes(t.status));
  $('#btnDelete').disabled = !has;
  $('#btnOpen').disabled = !(t && t.status === 'done');
  $('#btnFolder').disabled = !has;
}

// ---- menubar dropdowns ----
const MENUS = {
  task: [
    { label: '添加新下载...', act: () => window.api.newDownload({}) },
    { sep: true },
    { label: '全部开始', act: () => resumeAll() },
    { label: '全部暂停', act: () => pauseAll() },
    { sep: true },
    { label: '退出', act: () => window.api.quit() },
  ],
  file: [
    { label: '打开下载文件夹', act: async () => window.api.openFolder(await window.api.defaultDir()) },
    { label: '从剪贴板添加URL', act: () => addFromClipboard() },
  ],
  download: [
    { label: '恢复选中', act: () => selectedId && window.api.resume(selectedId) },
    { label: '暂停选中', act: () => selectedId && window.api.pause(selectedId) },
    { label: '删除选中', act: () => $('#btnDelete').click() },
    { sep: true },
    { label: '清空所有任务', act: () => clearAllTasks() },
    { sep: true },
    { label: '选项/设置...', act: () => window.api.openSettings() },
  ],
  view: [
    { label: '刷新', act: () => location.reload() },
    { label: '打开进度窗口', act: () => selectedId && window.api.openProgress(selectedId) },
  ],
  help: [
    { label: '安装浏览器插件 (Chrome / Edge)...', act: () => window.api.showExtension && window.api.showExtension() },
    { sep: true },
    { label: '更新解析内核 (yt-dlp)', act: () => window.api.updateCore && window.api.updateCore() },
    { sep: true },
    { label: '关于 XDM', act: () => window.api.showAbout && window.api.showAbout() },
  ],
};
const dropdown = $('#dropdown');
function showMenu(name, x) {
  const items = MENUS[name]; if (!items) return;
  dropdown.innerHTML = '';
  for (const it of items) {
    if (it.sep) { const d = document.createElement('div'); d.className = 'sep'; dropdown.appendChild(d); continue; }
    const d = document.createElement('div'); d.className = 'mi'; d.textContent = it.label;
    d.onclick = () => { hideMenu(); it.act(); };
    dropdown.appendChild(d);
  }
  dropdown.style.left = x + 'px';
  dropdown.style.top = '22px';
  dropdown.style.display = 'block';
}
function hideMenu() { dropdown.style.display = 'none'; }
document.querySelectorAll('.menu').forEach((m) => {
  m.onclick = async (e) => {
    if (dropdown.style.display === 'block' && dropdown._for === m.dataset.menu) { hideMenu(); return; }
    dropdown._for = m.dataset.menu;
    showMenu(m.dataset.menu, m.getBoundingClientRect().left);
  };
});
document.addEventListener('click', (e) => { if (!e.target.classList.contains('menu')) hideMenu(); });

// 从剪贴板添加：剪贴板里是链接就直接带入「下载文件信息」
async function addFromClipboard() {
  let text = '';
  try { text = ((await window.api.clipboardRead()) || '').trim(); } catch (e) {}
  if (/^(https?:\/\/|magnet:)/i.test(text)) window.api.newDownload({ url: text });
  else window.api.newDownload({});
}
// 快捷键（与 Electron 版菜单一致）：Ctrl+N 新建、Ctrl+V 从剪贴板添加、Ctrl+, 设置、F5 刷新
document.addEventListener('keydown', (e) => {
  const inInput = /^(INPUT|TEXTAREA|SELECT)$/.test((e.target && e.target.tagName) || '');
  if (e.ctrlKey && !e.shiftKey && !e.altKey) {
    const k = e.key.toLowerCase();
    if (k === 'n') { e.preventDefault(); window.api.newDownload({}); }
    else if (k === 'v' && !inInput) { e.preventDefault(); addFromClipboard(); }
    else if (k === ',') { e.preventDefault(); window.api.openSettings(); }
  } else if (e.key === 'F5') { e.preventDefault(); location.reload(); }
});

function resumeAll() { for (const t of tasks.values()) if (['paused','error','queued'].includes(t.status)) window.api.resume(t.id); }
function pauseAll() { for (const t of tasks.values()) if (['downloading','connecting','queued'].includes(t.status)) window.api.pause(t.id); }

// Escape hatch for tasks that refuse to disappear (e.g. an entry corrupted by
// an older build). Clears everything from the list unconditionally.
async function clearAllTasks() {
  if (!tasks.size) { alert('列表已经是空的'); return; }
  if (!confirm(`清空全部 ${tasks.size} 个任务？\n\n仅从列表移除，不会删除已下载的文件。`)) return;
  await window.api.removeAll(false);
  tasks.clear(); checkedIds.clear(); selectedId = null;
  render(); updateToolbar();
}

// native menu events (from application menu)
window.api.onMenu((m) => {
  if (m === 'resumeAll') resumeAll();
  else if (m === 'pauseAll') pauseAll();
  else if (m === 'resumeSelected') selectedId && window.api.resume(selectedId);
  else if (m === 'pauseSelected') selectedId && window.api.pause(selectedId);
  else if (m === 'deleteSelected') $('#btnDelete').click();
  else if (m === 'clearAll') clearAllTasks();
  else if (m === 'refresh') location.reload();
});
$('#btnResume').onclick = () => selectedId && window.api.resume(selectedId);
$('#btnPause').onclick = () => selectedId && window.api.pause(selectedId);
$('#btnPauseAll').onclick = () => { for (const t of tasks.values()) if (['downloading', 'connecting', 'queued'].includes(t.status)) window.api.pause(t.id); };
$('#btnDelete').onclick = () => {
  if (!selectedId) return;
  const del = confirm('同时删除已下载的文件？\n\n确定 = 删除文件\n取消 = 仅从列表移除');
  // The main process emits 'task:remove'; onTaskRemove drops it from the list.
  // Deleting locally here as well used to race with the cancel() 'error' update
  // and re-insert the row (needing a second click).
  window.api.remove(selectedId, del);
};
$('#btnOpen').onclick = () => { const t = tasks.get(selectedId); if (t) window.api.openFile(t.dir + '/' + t.filename); };
$('#btnFolder').onclick = () => { const t = tasks.get(selectedId); if (t) window.api.openFolder(t.dir); };

// categories
document.querySelectorAll('.cat').forEach((el) => {
  el.onclick = () => {
    document.querySelectorAll('.cat').forEach((c) => c.classList.remove('active'));
    el.classList.add('active'); currentCat = el.dataset.cat; render();
  };
});

// ---- add modal ----
const modal = $('#addModal');
let _pendingKind = null;
let _pendingHeaders = null;
async function openAdd(prefill = {}) {
  $('#inUrl').value = prefill.url || '';
  $('#inName').value = prefill.filename || '';
  $('#inConn').value = 8; $('#inRate').value = 0;
  $('#inDir').value = prefill.dir || (await window.api.defaultDir());
  $('#inHeaders').value = prefill.headers ? Object.entries(prefill.headers).map(([k, v]) => `${k}: ${v}`).join('\n') : '';
  _pendingKind = prefill.kind || null;
  _pendingHeaders = prefill.headers || null;
  const kindLabel = { hls: 'HLS 视频流', dash: 'DASH 视频流' }[_pendingKind];
  $('#kindBadge').textContent = kindLabel || '';
  $('#kindBadge').style.display = kindLabel ? 'inline-block' : 'none';
  modal.classList.remove('hidden');
  $('#inUrl').focus();
}
// 暴露给 Tauri 垫片：api.newDownload 直接复用内联对话框
window.openAdd = openAdd;

function parseHeaders(text) {
  const h = {};
  for (const line of (text || '').split('\n')) {
    const idx = line.indexOf(':');
    if (idx > 0) {
      const k = line.slice(0, idx).trim();
      const v = line.slice(idx + 1).trim();
      if (k && v) h[k] = v;
    }
  }
  return Object.keys(h).length ? h : null;
}
$('#btnAdd').onclick = () => window.api.newDownload({});

window.api.onSniff((data) => {
  const raw = data.items || [data];
  // 视频站链接（kind=ytdlp）由 sniff:ytdlp 单独处理（直接进清晰度选择），这里排除避免弹两个窗口
  const items = raw.filter((it) => it && it.url && it.kind !== 'ytdlp');
  if (!items.length) return;
  if (items.length === 1) {
    window.api.newDownload({ url: items[0].url, filename: items[0].filename, kind: items[0].kind, headers: items[0].headers, size: items[0].size });
  } else {
    openBatch(items);
  }
});

// 浏览器插件推送的视频站链接（YouTube 等）：内核就绪且开启「弹出清晰度选择」时直接开清晰度窗；
// 内核未就绪交给「下载文件信息」窗口（自带升级引导，升级完按设置进清晰度选择）；关闭了清晰度询问就直接按最高画质入队。
if (window.api.onSniffYtdlp) window.api.onSniffYtdlp(async (data) => {
  const url = data && data.url;
  if (!url) return;
  let ready = false;
  try { ready = await window.api.kernelReady(); } catch (e) {}
  if (!ready) {
    window.api.newDownload({ url, filename: (data && data.title) || null, headers: (data && data.headers) || null });
    return;
  }
  let s = {};
  try { s = (await window.api.getSettings()) || {}; } catch (e) {}
  if (s.askVideoQuality === false) {
    const dir = await window.api.defaultDir();
    const selector = await window.api.ytdlpBuildSelector('best');
    const id = await window.api.add({
      url, kind: 'ytdlp', formatSelector: selector, dir,
      title: (data && data.title) || '', headers: (data && data.headers) || null,
      connections: 8, maxRate: 0, openProgress: true,
    });
    if (id != null && s.showProgressOnStart !== false) window.api.openProgress(id);
    return;
  }
  window.api.openQuality({ url, title: (data && data.title) || null, headers: (data && data.headers) || null });
});
$('#btnCancel').onclick = () => modal.classList.add('hidden');
$('#btnBrowse').onclick = async () => { const d = await window.api.chooseDir(); if (d) $('#inDir').value = d; };
// ---- 解析内核升级门槛（视频下载需要 yt-dlp/ffmpeg）----
let _afterKernel = null;
function showKernel() { const m = document.getElementById('kernelModal'); if (m) m.style.display = 'flex'; }
function hideKernel() { const m = document.getElementById('kernelModal'); if (m) m.style.display = 'none'; }
async function isVideoUrl(url) {
  try { return await window.api.ytdlpIsVideo(url); } catch (e) { return false; }
}
// 视频链接且内核未就绪 → 弹升级框；否则直接执行 proceed()
async function gateVideo(url, proceed) {
  if (await isVideoUrl(url) || _pendingKind === 'hls' || _pendingKind === 'dash') {
    let ready = false;
    try { ready = await window.api.kernelReady(); } catch (e) {}
    if (!ready) { _afterKernel = proceed; showKernel(); return; }
  }
  proceed();
}
(function () {
  const up = document.getElementById('kernelUpgrade');
  const ca = document.getElementById('kernelCancel');
  if (window.api.onKernelProgress) window.api.onKernelProgress((p) => {
    const bar = document.getElementById('kernelBar');
    const msg = document.getElementById('kernelMsg');
    if (bar) bar.style.width = (p.pct || 0) + '%';
    if (msg && p.message) msg.textContent = p.message;
  });
  if (up) up.onclick = async () => {
    document.getElementById('kernelProgWrap').style.display = 'block';
    up.disabled = true; ca.disabled = true; up.textContent = '升级中…';
    try {
      await window.api.kernelInstall();
      document.getElementById('kernelBar').style.width = '100%';
      document.getElementById('kernelMsg').textContent = '内核已就绪，开始下载…';
      setTimeout(() => {
        hideKernel();
        up.disabled = false; ca.disabled = false; up.textContent = '升级';
        document.getElementById('kernelProgWrap').style.display = 'none';
        if (_afterKernel) { const f = _afterKernel; _afterKernel = null; f(); }
      }, 700);
    } catch (e) {
      document.getElementById('kernelMsg').textContent = '升级失败：' + e + '（请检查网络/代理后重试）';
      up.disabled = false; ca.disabled = false; up.textContent = '重试';
    }
  };
  if (ca) ca.onclick = () => { _afterKernel = null; hideKernel(); };
})();

$('#btnStart').onclick = async () => {
  const url = $('#inUrl').value.trim();
  if (!url) return alert('请输入 URL');
  const customHeaders = parseHeaders($('#inHeaders').value);
  const opts = {
    url, dir: $('#inDir').value, filename: $('#inName').value.trim() || null,
    kind: _pendingKind, headers: customHeaders || _pendingHeaders,
    connections: parseInt($('#inConn').value) || 8,
    maxRate: (parseInt($('#inRate').value) || 0) * 1024,
  };
  gateVideo(url, async () => {
    const id = await window.api.add(opts);
    modal.classList.add('hidden');
    window.api.openProgress(id);   // 弹出进度窗口
  });
};

// ---- IPC events ----
window.api.onTaskLog((p) => { console.log(p.line); });
window.api.onTaskRemove((p) => {
  tasks.delete(p.id);
  checkedIds.delete(p.id);
  if (selectedId === p.id) selectedId = null;
  render(); updateToolbar();
});
window.api.onTaskUpdate((s) => {
  tasks.set(s.id, s);
  if (s.status === 'error' && s.error) console.error(`[任务 ${s.id}] 错误: ${s.error}`);
  render(); updateToolbar();
});
window.api.onTaskInfo((p) => {
  const info = p.info || {};
  if (info.chosen) {
    console.log(`[任务 ${p.id}] 选中清晰度: ${info.chosen.resolution || info.chosen.bandwidth} (共 ${info.variants.length} 个可选)`);
  }
  if (info.warning) {
    console.warn(`[任务 ${p.id}] ${info.warning}`);
  }
});
async function openBatch(items) {
  const dir = await window.api.defaultDir();
  const ok = confirm(`嗅探到 ${items.length} 个资源，全部加入下载队列？`);
  if (!ok) { openAdd({ url: items[0].url, filename: items[0].filename, kind: items[0].kind }); return; }
  for (const it of items) {
    await window.api.add({
      url: it.url, dir, filename: it.filename || null,
      kind: it.kind || null, headers: it.headers || null,
      connections: 8, maxRate: 0,
    });
  }
}

// initial load
setupBulkActions();
(async () => {
  if (window.initI18n) await window.initI18n();
  for (const s of await window.api.list()) tasks.set(s.id, s); render(); updateToolbar();
})();

// 自定义标题栏窗口控制
(function () {
  const min = document.getElementById('winMin');
  const max = document.getElementById('winMax');
  const close = document.getElementById('winClose');
  if (min) min.addEventListener('click', () => window.api.winMinimize && window.api.winMinimize());
  if (max) max.addEventListener('click', () => window.api.winMaximize && window.api.winMaximize());
  if (close) close.addEventListener('click', () => window.api.winClose && window.api.winClose());
})();

// ---- 顶部「选项」按钮：直接打开设置窗口 ----
(function () {
  const btnOpt = document.getElementById('btnOptions');
  if (btnOpt) btnOpt.addEventListener('click', () => window.api.openSettings());
})();