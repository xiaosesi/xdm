'use strict';
const $ = (s) => document.querySelector(s);
let _prefill = {};
let _dir = '';

function fmtSize(b) {
  if (b == null) return '—';
  const u = ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0, n = b;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return n.toFixed(i >= 3 ? 2 : (i === 0 ? 0 : 1)) + ' ' + u[i];
}
function guessCategory(name) {
  const ext = (name.split('.').pop() || '').toLowerCase();
  if (['mp4','mkv','avi','mov','flv','webm','ts','m4v'].includes(ext)) return '视频';
  if (['mp3','flac','wav','aac','m4a','ogg'].includes(ext)) return '音乐';
  if (['exe','msi','dmg','apk','deb','rpm'].includes(ext)) return '程序';
  if (['zip','rar','7z','tar','gz','xz'].includes(ext)) return '压缩包';
  if (['pdf','doc','docx','xls','xlsx','ppt','pptx','txt','epub','gguf'].includes(ext)) return '文档';
  return '常规';
}
function nameFromUrl(url) {
  try { const u = new URL(url); let n = decodeURIComponent(u.pathname.split('/').pop() || ''); return n.split('?')[0] || 'download'; }
  catch (e) { return 'download'; }
}
function parseHeaders(text) {
  const h = {};
  for (const line of (text || '').split('\n')) {
    const i = line.indexOf(':');
    if (i > 0) { const k = line.slice(0, i).trim(), v = line.slice(i + 1).trim(); if (k && v) h[k] = v; }
  }
  return Object.keys(h).length ? h : null;
}

// 清理插件嗅探到的网页标题："(153) 标题 - YouTube" → "标题"
function cleanTitle(name) {
  if (!name) return name;
  let n = String(name).trim();
  n = n.replace(/^\(\d+\+?\)\s*/, '');                      // YouTube 未读通知数 "(153) "
  n = n.replace(/\s*[-–|]\s*(YouTube( Music)?|Bilibili|TikTok|Vimeo|Twitch|Instagram|Facebook|Dailymotion|Reddit|微博|小红书)\s*$/i, '');
  n = n.replace(/_哔哩哔哩_bilibili\s*$/i, '').replace(/[-_]\s*bilibili\s*$/i, '');
  n = n.replace(/\s*-\s*抖音\s*$/, '');
  n = n.replace(/\s+(on|\/)\s+X(:.*)?$/i, '').replace(/\s*\/\s*Twitter$/i, '');
  n = n.replace(/[\\/:*?"<>|\r\n\t]+/g, ' ').replace(/\s{2,}/g, ' ').trim();
  return n.slice(0, 150) || String(name).trim();
}
window.cleanTitle = cleanTitle;

async function applyPrefill(p) {
  _prefill = p || {};
  const url = _prefill.url || '';
  $('#urlBox').value = url;
  if (_prefill.filename) _prefill.filename = cleanTitle(_prefill.filename);
  const name = _prefill.filename || (url ? nameFromUrl(url) : '');
  _dir = _prefill.dir || (await window.api.defaultDir());
  $('#saveAs').value = name ? _dir + sep(_dir) + name : _dir + sep(_dir) + 'download';
  $('#dirBox').textContent = _dir;
  $('#fileSize').textContent = fmtSize(_prefill.size);
  if (name) $('#category').value = guessCategory(name);
  if (_prefill.headers) {
    $('#headers').value = Object.entries(_prefill.headers).map(([k, v]) => `${k}: ${v}`).join('\n');
  }
}
function sep(d) { return (d.endsWith('\\') || d.endsWith('/')) ? '' : '\\'; }

// When the user types/pastes a URL, update the suggested filename + category.
function onUrlChanged() {
  const url = $('#urlBox').value.trim();
  _prefill.url = url;
  if (!url) return;
  const name = nameFromUrl(url);
  const cur = $('#saveAs').value;
  // only auto-fill the name if the user hasn't customized the save path's filename
  if (!cur || /[\\/]download$/.test(cur) || /[\\/][^\\/]*$/.test(cur)) {
    $('#saveAs').value = _dir + sep(_dir) + name;
    $('#category').value = guessCategory(name);
  }
}

window.api.onPrefill((p) => applyPrefill(p));
$('#urlBox').addEventListener('input', onUrlChanged);
$('#urlBox').addEventListener('paste', () => setTimeout(onUrlChanged, 0));

$('#browse').onclick = async () => {
  const cur = $('#saveAs').value.split(/[\\/]/).pop();
  const picked = await window.api.chooseSaveAs(cur);
  if (picked) { $('#saveAs').value = picked; _dir = picked.replace(/[\\/][^\\/]*$/, ''); $('#dirBox').textContent = _dir; }
};

function collectOpts() {
  const full = $('#saveAs').value;
  const dir = full.replace(/[\\/][^\\/]*$/, '');
  const filename = full.split(/[\\/]/).pop();
  return {
    url: $('#urlBox').value.trim(),
    dir, filename,
    kind: _prefill.kind || null,
    headers: parseHeaders($('#headers').value) || _prefill.headers || null,
    connections: parseInt($('#conn').value) || 8,
    maxRate: (parseInt($('#rate').value) || 0) * 1024,
    openProgress: true,
  };
}

// ---- 解析内核升级门槛 ----
let _afterKernel = null;
function showKernel() { document.getElementById('kernelModal').style.display = 'flex'; }
function hideKernel() { document.getElementById('kernelModal').style.display = 'none'; }
async function isVideoUrl(url) {
  try { return await window.api.ytdlpIsVideo(url); } catch (e) { return false; }
}
// 视频链接且内核未就绪 → 先弹升级框；否则直接执行
async function gateVideo(url, proceed) {
  const isStream = _prefill.kind === 'hls' || _prefill.kind === 'dash';
  if (isStream || await isVideoUrl(url)) {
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

async function getSettings() {
  try { return (await window.api.getSettings()) || {}; } catch (e) { return {}; }
}
$('#start').onclick = async () => {
  const url = $('#urlBox').value.trim();
  if (!url) { $('#urlBox').focus(); return; }
  const opts = collectOpts();
  gateVideo(url, async () => {
    const s = await getSettings();
    // 视频站链接：按设置先弹清晰度选择（与 Electron 版一致）
    const isStream = _prefill.kind === 'hls' || _prefill.kind === 'dash';
    if (!isStream && s.askVideoQuality !== false && await isVideoUrl(url)) {
      await window.api.openQuality({ url, title: _prefill.filename || null, headers: opts.headers });
      window.api.closeSelf();
      return;
    }
    const id = await window.api.add(opts);
    if (id == null) return; // 添加失败：已弹提示，保留本窗口
    if (s.showProgressOnStart !== false) window.api.openProgress(id);
    window.api.closeSelf();
  });
};
$('#later').onclick = async () => {
  const url = $('#urlBox').value.trim();
  if (!url) { $('#urlBox').focus(); return; }
  const opts = collectOpts();
  opts.startPaused = true;
  gateVideo(url, async () => {
    const id = await window.api.add(opts);
    if (id == null) return;
    window.api.closeSelf();
  });
};
$('#cancel').onclick = () => window.api.closeSelf();
$('#addCat').onclick = () => {
  const name = prompt('新增分类名称：');
  if (name) { const o = document.createElement('option'); o.value = o.textContent = name; $('#category').appendChild(o); $('#category').value = name; }
};

document.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && e.target.id !== 'urlBox') $('#start').click();
  if (e.key === 'Escape') window.api.closeSelf();
});
