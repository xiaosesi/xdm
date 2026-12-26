'use strict';
const $ = (s) => document.querySelector(s);
let taskId = null;
let snap = null;

// 应用界面语言（静态标签）
(async () => { if (window.initI18n) { try { await window.initI18n(); } catch (e) {} } })();

function fmtSize(b) {
  if (b == null) return '—';
  const u = ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0, n = b;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return n.toFixed(i >= 3 ? 3 : (i === 0 ? 0 : 2)) + ' ' + u[i];
}
function fmtSpeed(b) { return (b > 0 ? fmtSize(b) + '/秒' : '0 B/秒'); }
function fmtEta(sec) {
  if (sec == null || !isFinite(sec) || sec <= 0) return '—';
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = Math.floor(sec % 60);
  const parts = [];
  if (h) parts.push(h + ' 时');
  if (h || m) parts.push(m + ' 分');
  parts.push(s + ' 秒');
  return parts.join(' ');
}
const STATUS_TEXT = {
  queued: '排队中...', connecting: '正在连接...', downloading: '正在接收数据...',
  merging: '正在合并...', paused: '已暂停', done: '下载完成', error: '错误',
};

window.api.onProgressInit((d) => {
  taskId = d.taskId;
  if (d.snap) { snap = d.snap; render(); }
});
window.api.onTaskUpdate((s) => {
  if (taskId == null || s.id !== taskId) return;
  snap = s; render();
});

function shortUrl(url) {
  if (!url) return '';
  try {
    const u = new URL(url);
    // strip query/signature entirely; show host + path only
    let s = u.origin + u.pathname;
    if (s.length > 90) s = s.slice(0, 87) + '…';
    return s;
  } catch (e) {
    return url.split('?')[0].slice(0, 90);
  }
}

function render() {
  if (!snap) return;
  const urlEl = $('#url');
  urlEl.textContent = shortUrl(snap.url);
  urlEl.title = snap.url || '';
  const st = $('#stStatus');
  st.textContent = snap.status === 'error' && snap.error ? ('错误：' + snap.error) : (STATUS_TEXT[snap.status] || snap.status);
  st.className = 'v ' + (snap.status === 'error' ? 'err' : 'status');

  const total = snap.total;
  const done = snap.kind === 'hls' || snap.kind === 'dash' ? (snap.bytes || 0) : (snap.downloaded || 0);
  const pct = total ? Math.min(100, (done / total) * 100) : (snap.progress || 0) * 100;

  $('#stSize').textContent = fmtSize(total);
  $('#stDone').textContent = fmtSize(done) + (total ? `（${pct.toFixed(2)} %）` : '');
  $('#stSpeed').textContent = fmtSpeed(snap.speed || 0);
  const eta = (snap.speed > 0 && total) ? (total - done) / snap.speed : null;
  $('#stEta').textContent = fmtEta(eta);
  $('#stResume').textContent = snap.kind === 'http'
    ? (snap.segments && snap.segments.length > 1 ? '能够' : (snap.segments && snap.segments[0] && Number.isFinite(snap.segments[0].end) ? '能够' : '未知'))
    : '流式（合并后完成）';

  $('#ovBar').style.width = pct + '%';
  $('#ovPct').textContent = pct.toFixed(0) + '%';

  // title: brand + domain, then progress ("XDM ·（xdm.9tmk.com） 10% filename")
  document.title = `XDM  ·  （xdm.9tmk.com）  ${pct.toFixed(0)}% ${snap.filename || '下载进度'}`;

  // 下载完成选项：完成时触发一次
  if (snap.status === 'done' && !window.__doneHandled) {
    window.__doneHandled = true;
    try {
      const of = document.getElementById('doneOpenFolder');
      const ofile = document.getElementById('doneOpenFile');
      const oclose = document.getElementById('doneClose');
      if (ofile && ofile.checked && window.api.openFile && snap.filepath) window.api.openFile(snap.filepath);
      else if (of && of.checked && window.api.openFolder && snap.dir) window.api.openFolder(snap.dir);
      if (oclose && oclose.checked) setTimeout(() => window.api.closeSelf(), 800);
    } catch (e) {}
  }

  drawBlocks();
  renderThreads();
  updateButtons();
}

// ---- Layer 2: canvas block progress ----
function drawBlocks() {
  const canvas = $('#blocks');
  const ctx = canvas.getContext('2d');
  // match canvas resolution to display size for crisp rendering
  const cssW = canvas.clientWidth || 640;
  const dpr = window.devicePixelRatio || 1;
  if (canvas.width !== Math.floor(cssW * dpr)) { canvas.width = Math.floor(cssW * dpr); }
  const W = canvas.width, H = canvas.height;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, W, H);

  const total = snap.total;
  const segs = snap.segments || [];
  if (!total || !segs.length) {
    // no segment info (stream): show a single overall fill
    const p = snap.progress || 0;
    ctx.fillStyle = '#eceff1'; ctx.fillRect(0, 0, W, H);
    ctx.fillStyle = '#4a90d9'; ctx.fillRect(0, 0, W * p, H);
    return;
  }

  // background
  ctx.fillStyle = '#eceff1';
  ctx.fillRect(0, 0, W, H);

  for (const s of segs) {
    const x0 = Math.floor((s.start / total) * W);
    const x1 = Math.ceil(((s.end + 1) / total) * W);
    const segW = Math.max(1, x1 - x0);
    // downloaded portion within this segment
    const doneBytes = Math.max(0, Math.min((s.cur ?? s.start) - s.start, s.end - s.start + 1));
    const doneW = Math.round((doneBytes / (s.end - s.start + 1)) * segW);

    // undownloaded part of the segment: light
    ctx.fillStyle = '#dfe4e8';
    ctx.fillRect(x0, 0, segW, H);
    // downloaded part: blue gradient
    const grad = ctx.createLinearGradient(0, 0, 0, H);
    grad.addColorStop(0, '#5db0ff'); grad.addColorStop(1, '#2f7be0');
    ctx.fillStyle = s.done ? '#2e7d32' : grad;
    ctx.fillRect(x0, 0, doneW, H);
    // thread start marker (red tick)
    ctx.fillStyle = '#e53935';
    ctx.fillRect(x0, 0, 2, H);
    // segment divider
    ctx.fillStyle = '#b7bcc0';
    ctx.fillRect(x1 - 1, 0, 1, H);
  }
  // outer border
  ctx.strokeStyle = '#b7bcc0';
  ctx.strokeRect(0.5, 0.5, W - 1, H - 1);
}

function renderThreads() {
  const tb = $('#threadBody');
  const segs = snap.segments || [];
  tb.innerHTML = '';
  segs.forEach((s, i) => {
    const dl = Math.max(0, (s.cur ?? s.start) - s.start);
    const info = s.done ? '完成' : (snap.status === 'downloading' ? '正在接收数据...' : (snap.status === 'paused' ? '已暂停' : '等待'));
    const tr = document.createElement('tr');
    tr.innerHTML = `<td class="col-n">${i + 1}</td><td class="col-dl">${fmtSize(dl)}</td><td>${info}</td>`;
    tb.appendChild(tr);
  });
}

function updateButtons() {
  const b = $('#btnPauseResume');
  if (['downloading', 'connecting', 'queued', 'merging'].includes(snap.status)) {
    b.textContent = '暂停'; b.disabled = false;
  } else if (['paused', 'error'].includes(snap.status)) {
    b.textContent = '继续'; b.disabled = false;
  } else if (snap.status === 'done') {
    b.textContent = '打开'; b.disabled = false;
  }
}

$('#btnPauseResume').onclick = () => {
  if (!snap) return;
  if (['downloading', 'connecting', 'queued', 'merging'].includes(snap.status)) window.api.pause(taskId);
  else if (['paused', 'error'].includes(snap.status)) window.api.resume(taskId);
  else if (snap.status === 'done') window.api.openFile(snap.dir + '/' + snap.filename);
};
$('#btnCancel').onclick = () => window.api.closeSelf();

$('#toggleDetails').onclick = () => {
  document.body.classList.toggle('details-hidden');
  $('#toggleDetails').textContent = document.body.classList.contains('details-hidden') ? '>> 显示细节' : '<< 隐藏细节';
  if (!document.body.classList.contains('details-hidden')) setTimeout(drawBlocks, 0);
};

document.querySelectorAll('.tab').forEach((t) => {
  t.onclick = () => {
    document.querySelectorAll('.tab').forEach((x) => x.classList.remove('active'));
    t.classList.add('active');
    // 切换对应内容面板
    const target = t.getAttribute('data-tab');
    document.querySelectorAll('.pane').forEach((p) => {
      p.style.display = (p.getAttribute('data-pane') === target) ? '' : 'none';
    });
  };
});

// 速度限制：应用（暂用全局限速；打开设置调整）
const limitApply = document.getElementById('limitApply');
if (limitApply) limitApply.onclick = () => {
  if (window.api.openSettings) window.api.openSettings();
};

window.addEventListener('resize', () => { if (snap) drawBlocks(); });
