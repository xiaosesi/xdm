'use strict';
// XDM 下载助手 — MV3 service worker
// 与 XDM 本地嗅探服务通信：POST http://127.0.0.1:<port>/sniff（GET /ping 做健康检查）

importScripts('lib.js');
const U = self.XDMUtil;

const DEFAULTS = { port: 37651, intercept: true, sniff: true };
const MAX_ITEMS_PER_TAB = 60;
const PING_TIMEOUT_MS = 900;

const CTX_LINK = 'xdm-download-link';
const CTX_MEDIA = 'xdm-download-media';
const CTX_IMAGE = 'xdm-download-image';
const CTX_PAGE = 'xdm-download-page';

// ---------------- 设置 ----------------
async function getSettings() {
  let raw = {};
  try { raw = await chrome.storage.local.get(DEFAULTS); } catch (e) { raw = Object.assign({}, DEFAULTS); }
  const port = Number(raw.port);
  return {
    port: Number.isInteger(port) && port >= 1 && port <= 65535 ? port : DEFAULTS.port,
    intercept: raw.intercept !== false,
    sniff: raw.sniff !== false,
  };
}

// ---------------- 本地服务 ----------------
async function ping(port) {
  try {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), PING_TIMEOUT_MS);
    const resp = await fetch('http://127.0.0.1:' + port + '/ping', { cache: 'no-store', signal: ctl.signal });
    clearTimeout(timer);
    if (!resp.ok) return null;
    const j = await resp.json();
    if (j && j.name) return { name: String(j.name), version: String(j.version || '') };
    return null;
  } catch (e) {
    return null;
  }
}

async function postSniff(port, items) {
  const resp = await fetch('http://127.0.0.1:' + port + '/sniff', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ items }),
  });
  if (!resp.ok) throw new Error('XDM 返回 HTTP ' + resp.status);
  const j = await resp.json().catch(() => ({}));
  if (!j.ok) throw new Error('XDM 拒绝了请求');
  return true;
}

// ---------------- 请求头（Referer / Cookie / UA）----------------
async function buildHeaders(url, referer) {
  const h = {};
  if (referer && /^https?:\/\//i.test(referer)) h.Referer = referer;
  try { h['User-Agent'] = navigator.userAgent; } catch (e) {}
  try {
    const cookies = await chrome.cookies.getAll({ url });
    if (cookies && cookies.length) h.Cookie = cookies.map((c) => c.name + '=' + c.value).join('; ');
  } catch (e) {}
  return h;
}

// ---------------- 每标签页资源列表（storage.session，关浏览器即清）----------------
let storageChain = Promise.resolve();
function serial(fn) {
  const p = storageChain.then(fn, fn);
  storageChain = p.catch(() => {});
  return p;
}

async function getTabItems(tabId) {
  if (tabId == null || tabId < 0) return [];
  const key = 'tab:' + tabId;
  try {
    const o = await chrome.storage.session.get(key);
    return Array.isArray(o[key]) ? o[key] : [];
  } catch (e) {
    return [];
  }
}

async function updateBadge(tabId, count) {
  if (tabId == null || tabId < 0) return;
  try {
    if (count > 0) {
      await chrome.action.setBadgeBackgroundColor({ tabId, color: '#7e57c2' });
      await chrome.action.setBadgeText({ tabId, text: count > 99 ? '99+' : String(count) });
    } else {
      await chrome.action.setBadgeText({ tabId, text: '' });
    }
  } catch (e) {}
}

function saveTabItems(tabId, items) {
  if (tabId == null || tabId < 0) return Promise.resolve();
  return serial(async () => {
    const key = 'tab:' + tabId;
    try {
      if (items && items.length) await chrome.storage.session.set({ [key]: items });
      else await chrome.storage.session.remove(key);
    } catch (e) {}
    await updateBadge(tabId, items ? items.length : 0);
  });
}

function addTabItem(tabId, item) {
  return serial(async () => {
    const key = 'tab:' + tabId;
    let items = [];
    try {
      const o = await chrome.storage.session.get(key);
      items = Array.isArray(o[key]) ? o[key] : [];
    } catch (e) {}
    const idx = items.findIndex((x) => x.url === item.url);
    if (idx >= 0) items.splice(idx, 1);
    items.unshift(item);
    if (items.length > MAX_ITEMS_PER_TAB) items.length = MAX_ITEMS_PER_TAB;
    try { await chrome.storage.session.set({ [key]: items }); } catch (e) {}
    await updateBadge(tabId, items.length);
  });
}

/**
 * 视频站视频页：置顶一条 kind='ytdlp' 的「视频页」条目，交给 XDM 用解析内核下载整段视频。
 * 同标签页只保留当前页这一条视频页条目；已在列表里时只补/更新标题。
 */
function upsertPageItem(tabId, url, titleHint) {
  if (tabId == null || tabId < 0 || !U.isVideoPage(url)) return Promise.resolve();
  const clean = U.cleanPageTitle(titleHint);
  return serial(async () => {
    const key = 'tab:' + tabId;
    let items = [];
    try {
      const o = await chrome.storage.session.get(key);
      items = Array.isArray(o[key]) ? o[key] : [];
    } catch (e) {}
    const existing = items.find((x) => x.kind === 'ytdlp' && x.url === url);
    if (existing) {
      if (clean) existing.filename = clean;
    } else {
      items = items.filter((x) => x.kind !== 'ytdlp');
      items.unshift({ url, filename: clean, kind: 'ytdlp', type: 'page', mime: '', size: null, ts: Date.now() });
      if (items.length > MAX_ITEMS_PER_TAB) items.length = MAX_ITEMS_PER_TAB;
    }
    try { await chrome.storage.session.set({ [key]: items }); } catch (e) {}
    await updateBadge(tabId, items.length);
  });
}

// 每个标签页当前是否是「视频站视频页」：是的话只保留「视频页」条目，
// 不再收集页面里的 UI 提示音（YouTube 的 open.mp3 等）和小分片噪音。
const tabVideoCache = new Map();
async function isVideoTab(tabId) {
  if (tabId == null || tabId < 0) return false;
  if (tabVideoCache.has(tabId)) return tabVideoCache.get(tabId);
  let v = false;
  try { const tab = await chrome.tabs.get(tabId); v = U.isVideoPage((tab && tab.url) || ''); } catch (e) {}
  tabVideoCache.set(tabId, v);
  return v;
}

/** 兜底：popup 打开 / 刷新时按当前标签页 URL+标题补上视频页条目（扩展后加载、SW 重启都不怕） */
async function ensurePageItem(tabId, tabHint) {
  if (tabId == null || tabId < 0) return;
  let tab = tabHint || null;
  if (!tab) {
    try { tab = await chrome.tabs.get(tabId); } catch (e) { tab = null; }
  }
  if (!tab || !tab.url || !U.isVideoPage(tab.url)) return;
  tabVideoCache.set(tabId, true);
  // 先等当前标签页标题就绪（YouTube 标题异步更新）
  let title = tab.title || '';
  if (!title) {
    await new Promise((r) => setTimeout(r, 600));
    try { const t2 = await chrome.tabs.get(tabId); title = (t2 && t2.title) || ''; } catch (e) {}
  }
  await upsertPageItem(tabId, tab.url, title);
}

// ---------------- 资源嗅探（webRequest 只观察，不拦截不改包）----------------
chrome.webRequest.onHeadersReceived.addListener(
  (d) => {
    if (!d.tabId || d.tabId < 0) return;
    onResponse(d).catch(() => {});
  },
  { urls: ['<all_urls>'], types: ['main_frame', 'media', 'xmlhttprequest', 'object', 'other'] },
  ['responseHeaders', 'extraHeaders']
);

function headerOf(headers, name) {
  for (const h of headers || []) {
    if (String(h.name || '').toLowerCase() === name) return h.value || '';
  }
  return '';
}

async function onResponse(d) {
  // 1) 主文档：视频站的具体视频页 → 「视频页」条目（不受 sniff 开关影响，始终识别）
  if (d.type === 'main_frame') {
    const isVp = U.isVideoPage(d.url);
    tabVideoCache.set(d.tabId, isVp);
    if (isVp) {
      const items = await getTabItems(d.tabId);
      const cur = items.find((x) => x.kind === 'ytdlp' && x.url === d.url);
      if (!cur) {
        let title = '';
        try { const tab = await chrome.tabs.get(d.tabId); if (tab && tab.url === d.url) title = tab.title || ''; } catch (e) {}
        await upsertPageItem(d.tabId, d.url, title);
      } else if (!cur.filename) {
        let title = '';
        try { const tab = await chrome.tabs.get(d.tabId); if (tab && tab.url === d.url) title = tab.title || ''; } catch (e) {}
        if (title) await upsertPageItem(d.tabId, d.url, title);
      }
      return;
    }
  }

  // 2) 视频站视频页里不做普通资源嗅探（页面音效/分片只会刷屏），整段视频由「视频页」条目负责
  if (await isVideoTab(d.tabId)) return;

  const settings = await getSettings();
  if (!settings.sniff) return;

  const mime = headerOf(d.responseHeaders, 'content-type');
  const cd = headerOf(d.responseHeaders, 'content-disposition');
  const len = headerOf(d.responseHeaders, 'content-length');
  const cr = headerOf(d.responseHeaders, 'content-range');
  if (d.statusCode >= 400) return;

  // 主文档直接指向一个媒体文件/清单（地址栏打开 mp4、m3u8 等）
  const info = U.classify(d.url, mime);
  if (!info) return;

  // 分片响应过滤：206 + Content-Range 且没有总长度（或总长度为 *）→ 是切片不是整文件
  if (cr && !/\/\s*\d+\s*$/.test(cr)) return;
  if (d.statusCode === 206 && !cr && !info.kind) return;

  const n = parseInt(len, 10);
  await addTabItem(d.tabId, {
    url: d.url,
    filename: U.filenameFromDisposition(cd) || U.filenameFromUrl(d.url),
    kind: info.kind,
    type: info.type,
    mime: mime || '',
    size: Number.isFinite(n) && n > 0 ? n : null,
    ts: Date.now(),
  });
}

// 主框架换页 / 刷新 / SPA 跳转 → 同步清空与视频页条目
chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  const url = (tab && tab.url) || changeInfo.url || '';
  if (changeInfo.status === 'loading' || changeInfo.url) {
    tabVideoCache.set(tabId, U.isVideoPage(changeInfo.url || url));
  }
  if (changeInfo.status === 'loading') {
    saveTabItems(tabId, []).then(() => { if (U.isVideoPage(url)) upsertPageItem(tabId, url, tab && tab.title); });
    return;
  }
  if (changeInfo.url) {
    // SPA 路由变化（YouTube 从一个视频点进另一个视频）：旧列表作废，重认视频页
    if (U.isVideoPage(changeInfo.url)) {
      saveTabItems(tabId, []).then(() => upsertPageItem(tabId, changeInfo.url, tab && tab.title));
    } else {
      saveTabItems(tabId, []);
    }
    return;
  }
  if (changeInfo.title && U.isVideoPage(url)) {
    upsertPageItem(tabId, url, changeInfo.title);
  }
});
chrome.tabs.onRemoved.addListener((tabId) => { tabVideoCache.delete(tabId); saveTabItems(tabId, []); });

// ---------------- 右键菜单 ----------------
function createMenus() {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({ id: CTX_PAGE, title: '用 XDM 下载本页视频', contexts: ['page', 'frame'] });
    chrome.contextMenus.create({ id: CTX_LINK, title: '用 XDM 下载此链接', contexts: ['link'] });
    chrome.contextMenus.create({ id: CTX_MEDIA, title: '用 XDM 下载此媒体', contexts: ['video', 'audio'] });
    chrome.contextMenus.create({ id: CTX_IMAGE, title: '用 XDM 下载此图片', contexts: ['image'] });
  });
}
chrome.runtime.onInstalled.addListener(createMenus);
chrome.runtime.onStartup.addListener(createMenus);

function flashFail(tabId, message) {
  if (tabId == null || tabId < 0) return;
  try {
    chrome.action.setBadgeBackgroundColor({ tabId, color: '#d64545' });
    chrome.action.setBadgeText({ tabId, text: '!' });
    chrome.action.setTitle({ tabId, title: message });
    setTimeout(async () => {
      try {
        const items = await getTabItems(tabId);
        chrome.action.setTitle({ tabId, title: 'XDM 下载助手' });
        if (items.length > 0) {
          chrome.action.setBadgeBackgroundColor({ tabId, color: '#7e57c2' });
          chrome.action.setBadgeText({ tabId, text: items.length > 99 ? '99+' : String(items.length) });
        } else {
          chrome.action.setBadgeText({ tabId, text: '' });
        }
      } catch (e) {}
    }, 4000);
  } catch (e) {}
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const tabId = tab && tab.id;
  const settings = await getSettings();
  const xdm = await ping(settings.port);
  if (!xdm) {
    flashFail(tabId, '未检测到 XDM（端口 ' + settings.port + '），请先启动 XDM');
    return;
  }
  try {
    if (info.menuItemId === CTX_PAGE) {
      const pageUrl = info.pageUrl || (tab && tab.url) || '';
      if (!U.isVideoPage(pageUrl)) {
        flashFail(tabId, '当前页面不是支持的视频页（支持 YouTube / B 站 / 抖音 / X 等视频站的具体视频页）');
        return;
      }
      await postSniff(settings.port, [{
        url: pageUrl,
        filename: U.cleanPageTitle(tab && tab.title) || null,
        kind: 'ytdlp',
        headers: null,
        size: null,
      }]);
      return;
    }
    const url = info.linkUrl || info.srcUrl || '';
    if (!/^https?:\/\//i.test(url)) return;
    const headers = await buildHeaders(url, tab && tab.url);
    await postSniff(settings.port, [{ url, filename: U.filenameFromUrl(url), kind: null, headers, size: null }]);
  } catch (e) {
    flashFail(tabId, '发送到 XDM 失败：' + ((e && e.message) || e));
  }
});

// ---------------- 接管浏览器自带下载 ----------------
chrome.downloads.onCreated.addListener((item) => {
  interceptDownload(item).catch(() => {});
});

async function interceptDownload(item) {
  if (!item || item.byExtensionId) return;
  const settings = await getSettings();
  if (!settings.intercept) return;
  const url = item.finalUrl || item.url || '';
  if (!/^https?:\/\//i.test(url)) return; // blob: / data: 交给浏览器自己下
  const xdm = await ping(settings.port);
  if (!xdm) return; // XDM 没在运行：不拦，保持浏览器正常下载
  const filename = U.baseName(item.filename) || U.filenameFromUrl(url);
  const headers = await buildHeaders(url, item.referrer || null);
  await postSniff(settings.port, [{
    url,
    filename,
    kind: null,
    headers,
    size: item.totalBytes > 0 ? item.totalBytes : null,
  }]);
  // 成功送到 XDM 后再取消浏览器下载；取消失败只是多下一份，不影响 XDM
  try { await chrome.downloads.cancel(item.id); } catch (e) {}
  try { await chrome.downloads.erase({ id: item.id }); } catch (e) {}
}

// ---------------- 弹层消息 ----------------
chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  handleMessage(msg || {}, sender).then(sendResponse, (e) => sendResponse({ ok: false, error: String((e && e.message) || e) }));
  return true;
});

async function handleMessage(msg) {
  const tabId = typeof msg.tabId === 'number' ? msg.tabId : -1;
  switch (msg.type) {
    case 'popup:init': {
      await ensurePageItem(tabId);
      const settings = await getSettings();
      const [xdm, items] = await Promise.all([ping(settings.port), getTabItems(tabId)]);
      return { ok: true, settings, xdm, items, extensionVersion: chrome.runtime.getManifest().version };
    }
    case 'tab:refresh': {
      await ensurePageItem(tabId);
      const settings = await getSettings();
      const [xdm, items] = await Promise.all([ping(settings.port), getTabItems(tabId)]);
      return { ok: true, xdm, items };
    }
    case 'tab:clear': {
      await saveTabItems(tabId, []);
      return { ok: true };
    }
    case 'items:send': {
      const raw = Array.isArray(msg.items) ? msg.items : [];
      const list = raw.filter((it) => it && /^https?:\/\//i.test(it.url || ''));
      if (!list.length) return { ok: false, error: '没有可发送的链接' };
      const settings = await getSettings();
      const xdm = await ping(settings.port);
      if (!xdm) return { ok: false, error: '未检测到 XDM（端口 ' + settings.port + '），请先启动 XDM' };
      const referer = /^https?:\/\//i.test(msg.referer || '') ? msg.referer : null;
      const out = [];
      for (const it of list) {
        const kind = it.kind === 'hls' || it.kind === 'dash' || it.kind === 'ytdlp' ? it.kind : null;
        out.push({
          url: it.url,
          filename: it.filename || U.filenameFromUrl(it.url),
          kind,
          // 视频页交给 yt-dlp 自己处理站点请求（它需要的是原始 URL，不额外塞浏览器 Cookie/Referer）
          headers: kind === 'ytdlp' ? null : await buildHeaders(it.url, referer),
          size: Number.isFinite(it.size) && it.size > 0 ? it.size : null,
        });
      }
      try {
        await postSniff(settings.port, out);
      } catch (e) {
        return { ok: false, error: '发送失败：' + ((e && e.message) || e) };
      }
      return { ok: true, count: out.length };
    }
    case 'settings:save': {
      const s = msg.settings || {};
      const port = parseInt(s.port, 10);
      if (!Number.isInteger(port) || port < 1 || port > 65535) return { ok: false, error: '端口需为 1–65535' };
      const next = { port, intercept: s.intercept !== false, sniff: s.sniff !== false };
      await chrome.storage.local.set(next);
      const xdm = await ping(next.port);
      return { ok: true, settings: next, xdm };
    }
    default:
      return { ok: false, error: '未知消息：' + msg.type };
  }
}