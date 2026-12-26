'use strict';
// 小对话框：关于 / 强制更新 / 发现新版本 / 更新解析内核
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s == null ? '' : s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const close = () => window.api.closeSelf();

function head(title, sub) {
  return `<div class="head"><img src="logo.png" alt=""><div><h1>${esc(title)}</h1>${sub ? `<div class="sub">${esc(sub)}</div>` : ''}</div></div>`;
}
function buttons(list) {
  const foot = $('foot');
  foot.innerHTML = '';
  for (const b of list) {
    const el = document.createElement('button');
    el.className = b.primary ? 'pri' : 'sec';
    el.textContent = b.label;
    if (b.id) el.id = b.id;
    el.onclick = b.act;
    foot.appendChild(el);
  }
}
function msg(text, ok) {
  const m = $('msg');
  if (!m) return;
  m.className = 'msg ' + (ok ? 'ok' : 'err');
  m.textContent = text;
}

// ---- 关于 ----
function renderAbout(d) {
  $('main').innerHTML = head('XDM', '多线程下载器') + `
    <div class="card">
      <div class="row"><span class="k">版本</span><span class="v">${esc(d.version || '')}</span></div>
      <div style="margin-top:8px;color:#45526b">支持 HTTP 分段加速、HLS/DASH 视频流、视频画质选择，最高 64 线程。</div>
      <div style="margin-top:8px;color:#8a94a8;font-size:12px">视频解析使用 yt-dlp（Unlicense）与 FFmpeg（GPL，未修改，源码见 github.com/yt-dlp/FFmpeg-Builds）。</div>
    </div>`;
  buttons([{ label: '关闭', primary: true, act: close }]);
}

// ---- 强制更新：只能更新或退出 ----
function renderUpdate(d) {
  $('main').innerHTML = head('需要更新', '当前版本已停止支持') + `
    <div class="card warn">
      请更新到最新版本后继续使用。
      ${d.notes ? `<div style="margin-top:8px;white-space:pre-line">${esc(d.notes)}</div>` : ''}
    </div>`;
  const quit = () => window.api.quit();
  buttons([
    { label: '退出', act: quit },
    { label: '前往下载', id: 'btnUpdate', primary: true, act: async () => {
      const url = d.download_url || '';
      if (!url) return;
      try { await window.api.openExternal(url); } catch (e) {}
      quit();
    } },
  ]);
  if (!d.download_url) { const b = $('btnUpdate'); if (b) b.disabled = true; }
  // 关窗也等于退出
  try { window.__TAURI__.window.getCurrentWindow().onCloseRequested(() => window.api.quit()); } catch (e) {}
}

// ---- 发现新版本（普通更新）：立即下载 / 稍后 / 跳过此版本 ----
function renderUpdateSoft(d) {
  $('main').innerHTML = head('发现新版本 ' + (d.latest || ''), d.current ? '当前版本 ' + d.current : '') + `
    <div class="card">
      新版本已发布，建议更新。下载后安装即可，下载任务都会保留。
      ${d.notes ? `<div style="margin-top:8px;white-space:pre-line">${esc(d.notes)}</div>` : ''}
    </div>`;
  buttons([
    { label: '跳过此版本', act: async () => { try { await window.api.updateSkip(d.latest || ''); } catch (e) {} close(); } },
    { label: '稍后', act: close },
    { label: '立即下载', id: 'btnUpdate', primary: true, act: async () => {
      const url = d.download_url || '';
      if (!url) return;
      try { await window.api.openExternal(url); } catch (e) {}
      close();
    } },
  ]);
  if (!d.download_url) { const b = $('btnUpdate'); if (b) b.disabled = true; }
}

// ---- 更新解析内核（yt-dlp）----
function renderCore() {
  $('main').innerHTML = head('更新解析内核', 'YouTube 等网站解析失败时，通常更新 yt-dlp 即可解决') + `
    <div class="card">
      <div id="coreMsg">将从 GitHub 官方源下载最新版 yt-dlp，并做 SHA256 校验。</div>
      <div class="bar" id="bar" style="display:none"><div id="barIn"></div></div>
    </div><div class="msg" id="msg"></div>`;
  buttons([
    { label: '关闭', id: 'btnClose', act: close },
    { label: '开始更新', id: 'btnGo', primary: true, act: runCore },
  ]);
  window.api.onKernelProgress((p) => {
    $('bar').style.display = 'block';
    $('barIn').style.width = (p.pct || 0) + '%';
    if (p.message) $('coreMsg').textContent = p.message;
  });
}
async function runCore() {
  const go = $('btnGo'), cl = $('btnClose');
  go.disabled = true; cl.disabled = true; go.textContent = '更新中…';
  $('bar').style.display = 'block';
  try {
    const ver = await window.api.kernelUpdate();
    $('barIn').style.width = '100%';
    msg('yt-dlp 更新完成' + (ver ? '：' + ver : '') + '\n重新下载视频即可生效。', true);
    go.style.display = 'none';
  } catch (e) {
    const s = String(e);
    msg('更新失败：' + s + '\n若正在下载视频，请先暂停后再试；也可在「设置」里配置代理后重试。', false);
    go.disabled = false; go.textContent = '重试';
  }
  cl.disabled = false;
}

// ---- 安装浏览器插件（Chrome / Edge）----
function renderExtension(d) {
  const dir = d.dir || '';
  $('main').innerHTML = head('安装浏览器插件', '把浏览器里的下载交给 XDM') + `
    <div class="card">
      <ol>
        <li>打开 Chrome，地址栏输入 <span class="mono">chrome://extensions</span> 并回车（Edge 用 <span class="mono">edge://extensions</span>）。</li>
        <li>打开页面右上角的「开发者模式」。</li>
        <li>点「加载已解压的扩展程序」，选择下面这个文件夹：</li>
      </ol>
      <div class="mono" style="margin-top:8px;background:#f2f5fb;border-radius:6px;padding:7px 9px;font-size:12px">${esc(dir || '（扩展导出失败，可在安装目录下的 extension 文件夹中查找）')}</div>
      <div style="margin-top:8px;color:#66748f;font-size:12.5px">装好后工具栏会出现 XDM 图标：右键链接 / 视频 / 图片 →「用 XDM 下载」；播放视频时点图标可查看并发送本页资源；默认接管浏览器自带下载（可在图标弹层里关闭）。</div>
    </div>
    <div class="msg" id="msg"></div>`;
  buttons([
    { label: '复制目录', act: async () => {
      if (!dir) return;
      const ok = await window.api.clipboardWrite(dir);
      msg(ok ? '目录已复制' : '复制失败', !!ok);
    } },
    { label: '打开扩展目录', primary: true, act: async () => {
      if (!dir) return;
      try { await window.api.openFolder(dir); } catch (e) { msg('打开失败：' + e, false); }
    } },
    { label: '关闭', act: close },
  ]);
}

(async () => {
  const p = (await window.api.takePrefill()) || {};
  const d = p.data || {};
  switch (p.kind) {
    case 'about': renderAbout(d); break;
    case 'update': renderUpdate(d); break;
    case 'update-soft': renderUpdateSoft(d); break;
    case 'core': renderCore(); break;
    case 'extension': renderExtension(d); break;
    default: close();
  }
})();
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !document.querySelector('#btnGo[disabled]')) close(); });
