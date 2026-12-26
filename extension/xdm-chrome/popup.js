'use strict';
// XDM 下载助手 — 工具栏弹层
const U = window.XDMUtil;
const $ = (id) => document.getElementById(id);

let tab = null;
const state = { settings: { port: 37651, intercept: true, sniff: true }, xdm: null, items: [] };
const sent = new Set();

function send(msg) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage(msg, (resp) => {
      const err = chrome.runtime.lastError;
      if (err) resolve({ ok: false, error: err.message });
      else resolve(resp || { ok: false, error: '后台无响应' });
    });
  });
}

function fmtSize(b) {
  if (b == null) return '';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0, n = Number(b);
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return n.toFixed(i === 0 ? 0 : 1) + ' ' + u[i];
}

let toastTimer = null;
function toast(text, ok) {
  const el = $('toast');
  el.textContent = text;
  el.className = 'toast ' + (ok ? 'ok' : 'err');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.className = 'toast hidden'; }, 2200);
}

function itemName(it) {
  if (it.kind === 'ytdlp') return it.filename || U.cleanPageTitle(tab && tab.title) || hostOf(it.url);
  return it.filename || U.filenameFromUrl(it.url) || it.url;
}

function hostOf(url) {
  try { return new URL(url).hostname; } catch (e) { return ''; }
}

function renderStatus() {
  const online = !!state.xdm;
  const el = $('status');
  el.classList.toggle('on', online);
  el.classList.toggle('off', !online);
  $('statusText').textContent = online
    ? 'XDM 已运行' + (state.xdm.version ? ' · v' + state.xdm.version : '')
    : '未检测到 XDM（端口 ' + state.settings.port + '）';
  const hint = $('hint');
  if (online) {
    hint.textContent = '资源列表只保存在本机浏览器里';
    hint.className = 'hint';
  } else {
    hint.textContent = '请先启动 XDM' + (state.settings.port !== 37651 ? '，或到设置里核对端口' : '') + '，再发送';
    hint.className = 'hint warn';
  }
  $('btnSendAll').disabled = !online || !state.items.some((it) => !sent.has(it.url));
}

function renderList() {
  const list = $('list');
  list.textContent = '';
  $('count').textContent = String(state.items.length);
  $('empty').style.display = state.items.length ? 'none' : 'block';
  for (const it of state.items) {
    const row = document.createElement('div');
    row.className = 'item';

    const badge = document.createElement('span');
    badge.className = 'badge b-' + (it.kind || it.type || 'file');
    badge.textContent = U.kindLabel(it.kind, it.type);

    const mid = document.createElement('div');
    mid.className = 'mid';
    const nm = document.createElement('div');
    nm.className = 'nm';
    nm.textContent = itemName(it);
    nm.title = it.url;
    const sub = document.createElement('div');
    sub.className = 'sub';
    sub.textContent = it.kind === 'ytdlp'
      ? [hostOf(it.url), '整段视频 · 由 XDM 解析清晰度'].filter(Boolean).join(' · ')
      : [hostOf(it.url), it.size ? fmtSize(it.size) : ''].filter(Boolean).join(' · ');
    mid.appendChild(nm);
    mid.appendChild(sub);

    const btn = document.createElement('button');
    const isSent = sent.has(it.url);
    btn.className = 'send' + (isSent ? ' done' : '');
    btn.textContent = isSent ? '已发送' : '发送';
    btn.disabled = isSent || !state.xdm;
    btn.onclick = () => sendItems([it]);

    row.appendChild(badge);
    row.appendChild(mid);
    row.appendChild(btn);
    list.appendChild(row);
  }
  renderStatus();
}

async function refresh() {
  const r = await send({ type: 'tab:refresh', tabId: tab ? tab.id : -1 });
  if (r.ok) {
    state.xdm = r.xdm || null;
    state.items = r.items || [];
  }
  renderList();
}

async function sendItems(items) {
  if (!items.length) return;
  const btnAll = $('btnSendAll');
  btnAll.disabled = true;
  const r = await send({ type: 'items:send', tabId: tab ? tab.id : -1, items, referer: tab && tab.url });
  if (r.ok) {
    for (const it of items) sent.add(it.url);
    const hasPage = items.some((it) => it.kind === 'ytdlp');
    toast(hasPage ? '已发送到 XDM，稍候弹出清晰度选择' : '已发送到 XDM' + (items.length > 1 ? '（' + items.length + ' 项）' : ''), true);
    renderList();
  } else {
    toast(r.error || '发送失败', false);
    await refresh();
  }
}

(async function init() {
  try {
    const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
    tab = tabs && tabs[0] ? tabs[0] : null;
  } catch (e) {
    tab = null;
  }
  const r = await send({ type: 'popup:init', tabId: tab ? tab.id : -1 });
  if (r.ok) {
    state.settings = r.settings || state.settings;
    state.xdm = r.xdm || null;
    state.items = r.items || [];
  } else {
    toast(r.error || '初始化失败', false);
  }
  renderList();
})();

$('btnRefresh').onclick = async () => { await refresh(); toast('已刷新', true); };
$('btnClear').onclick = async () => {
  if (!state.items.length) return;
  await send({ type: 'tab:clear', tabId: tab ? tab.id : -1 });
  sent.clear();
  state.items = [];
  renderList();
  toast('已清空本页列表', true);
};
$('btnSendAll').onclick = () => {
  const todo = state.items.filter((it) => !sent.has(it.url));
  if (!todo.length) { toast('没有待发送的资源', false); return; }
  sendItems(todo);
};

// ---- 设置视图 ----
function openSettings() {
  $('inPort').value = state.settings.port;
  $('cbIntercept').checked = state.settings.intercept !== false;
  $('cbSniff').checked = state.settings.sniff !== false;
  $('setMsg').textContent = '';
  $('setMsg').className = 'hint';
  $('mainView').classList.add('hidden');
  $('settingsView').classList.remove('hidden');
}
$('btnSettings').onclick = openSettings;
$('btnBack').onclick = () => {
  $('settingsView').classList.add('hidden');
  $('mainView').classList.remove('hidden');
  renderList();
};
$('btnSave').onclick = async () => {
  const port = parseInt($('inPort').value, 10);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    $('setMsg').textContent = '端口需为 1–65535';
    $('setMsg').className = 'hint warn';
    return;
  }
  const r = await send({
    type: 'settings:save',
    settings: { port, intercept: $('cbIntercept').checked, sniff: $('cbSniff').checked },
  });
  if (r.ok) {
    state.settings = r.settings;
    state.xdm = r.xdm || null;
    $('setMsg').textContent = '已保存';
    $('setMsg').className = 'hint ok';
    setTimeout(() => {
      $('settingsView').classList.add('hidden');
      $('mainView').classList.remove('hidden');
      renderList();
    }, 450);
  } else {
    $('setMsg').textContent = r.error || '保存失败';
    $('setMsg').className = 'hint warn';
  }
};