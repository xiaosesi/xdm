'use strict';
const $ = (s) => document.querySelector(s);
let _url = null, _headers = null, _info = null, _choice = 'best', _dir = '';

function fmtSize(b) {
  if (b == null) return '未知';
  const u = ['B', 'KB', 'MB', 'GB']; let i = 0, n = b;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return n.toFixed(i ? 1 : 0) + ' ' + u[i];
}
function fmtDur(s) {
  if (!s) return '';
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = Math.floor(s % 60);
  return (h ? h + ':' : '') + String(m).padStart(2, '0') + ':' + String(sec).padStart(2, '0');
}

const YT_LOGIN_HELP = '<b>YouTube 需要登录状态</b>（提示「请登录以确认你不是机器人」）。<br>'
  + '这是 YouTube 对代理 / VPN 节点 IP 的风控，不是软件故障。<br><br>'
  + '<b>最有效的方法：带上 YouTube 登录状态</b><br>'
  + '1. 在 Chrome / Edge 里<b>登录 YouTube 账号</b>，打开这个视频页面；<br>'
  + '2. 在 Chrome / Edge 登录后打开视频页面的「设置 → 视频 Cookies」导入 cookies.txt（或选择 Firefox 直接读取）。<br><br>'
  + '其它方法：换一个人少的代理节点（代理开「全局」或「TUN」）；菜单「帮助 → <b>更新解析内核</b>」。';

let _probeSeq = 0;
window.api.onQualityLoad(async (prefill) => {
  _url = prefill.url; _headers = prefill.headers || null;
  _dir = await window.api.defaultDir();
  $('#path').textContent = '保存到：' + _dir;
  // Guard against a second (stale) load overwriting a good result: only the
  // latest probe is allowed to update the UI.
  const mySeq = ++_probeSeq;
  $('#err').style.display = 'none';
  $('#loading').style.display = 'block';
  const res = await window.api.ytdlpProbe(_url, _headers);
  if (mySeq !== _probeSeq) return; // a newer load started; ignore this result
  if (!res.ok) {
    $('#loading').style.display = 'none';
    $('#err').style.display = 'block';
    const err = res.error || '';
    // YouTube「确认你不是机器人」风控（翻墙节点 IP 被拦）：后端已自动换客户端重试过，仍失败 → 给操作指引
    if (/not a bot|Sign in to confirm|or --cookies for the authentication|YouTube 拦截了当前网络/i.test(err)) {
      $('#err').innerHTML = YT_LOGIN_HELP;
      return;
    }
    // YouTube「The page needs to be reloaded」：解析内核太旧 / 播放客户端被拒（后端已自动换客户端重试过）
    if (/page needs to be reloaded|playability status: UNPLAYABLE|解析内核版本太旧/i.test(err)) {
      $('#err').innerHTML = '<b>YouTube 拒绝了这次解析</b>（The page needs to be reloaded）。<br>'
        + '通常是解析内核版本太旧，YouTube 改了规则。<br><br>'
        + '请按以下方法处理：<br>'
        + '1. 菜单「帮助 → <b>更新解析内核</b>」，升级到最新版后再试（软件每天也会自动检查更新）；<br>'
        + '2. 仍不行请<b>换一个代理节点</b>再试。';
      return;
    }
    // YouTube 其它需要登录的情况（年龄限制、会员视频等）也走登录状态指引，不要显示抖音的说明
    if (/youtube\.com|youtu\.be/i.test(_url || '') && /cookies|Sign in|login/i.test(err)) {
      $('#err').innerHTML = YT_LOGIN_HELP;
      return;
    }
    // 抖音/需要 cookies 的错误 → 给明确指引
    if (/Fresh cookies|cookies.*needed|请先登录|login required|Sign in/i.test(err)) {
      $('#err').innerHTML = '解析失败：该视频需要浏览器 Cookies。<br><br>'
        + '请按以下步骤操作：<br>'
        + '1. 用 Chrome 或 Edge <b>登录网页版</b>（抖音 douyin.com）<br>'
        + '2. 打开 XDM「设置 → 视频 Cookies」，选择<b>你登录用的浏览器</b><br>'
        + '3. <b>完全关闭该浏览器</b>（Cookies 被占用时读不了），再重新下载<br><br>'
        + '<span style="color:#888">抖音等平台会不定期升级限制，若仍失败可能需要稍后再试。</span>';
    } else {
      $('#err').textContent = '解析失败：' + err + '\n\n请确认视频地址有效，或该视频需要登录后才能下载。';
    }
    return;
  }
  _info = res.info;
  $('#err').style.display = 'none';       // clear any earlier error on success
  renderInfo();
});

function renderInfo() {
  $('#title').textContent = _info.title || '视频';
  $('#sub').textContent = [(_info.uploader || ''), fmtDur(_info.duration)].filter(Boolean).join(' · ');
  if (_info.thumbnail) $('#thumb').style.backgroundImage = `url("${_info.thumbnail}")`;

  // Build quality presets from available video heights.
  const vids = (_info.formats || []).filter((f) => f.hasVideo && f.height);
  const heights = [...new Set(vids.map((f) => f.height))].sort((a, b) => b - a);
  const auds = (_info.formats || []).filter((f) => f.hasAudio && !f.hasVideo);

  const items = [];
  const dur = _info.duration || 0;   // 视频时长（秒），用于按码率估算大小
  // 用 filesize，缺失时用 码率(tbr,kbps) × 时长 / 8 估算（YouTube 常不返回精确大小）
  const sizeOf = (f) => {
    if (f.filesize) return f.filesize;
    if (f.filesize_approx) return f.filesize_approx;
    if (f.tbr && dur) return Math.round(f.tbr * 1000 / 8 * dur); // tbr 是 kbps
    return 0;
  };
  // best (highest) preset
  items.push({ id: 'best', q: '最高画质（自动合并音视频）', d: '推荐 · bestvideo+bestaudio', size: null, badge: '推荐' });
  // 选一条最佳音频用于合并大小估算
  const bestAud = auds.slice().sort((a, b) => sizeOf(b) - sizeOf(a))[0];
  const audSize = bestAud ? sizeOf(bestAud) : 0;
  for (const h of heights) {
    const f = vids.find((v) => v.height === h);
    // 合并大小 = 视频估算 + 最佳音频估算
    const est = sizeOf(f) + audSize;
    items.push({ id: h + 'p', q: `${h}p`, d: `${f.ext} · ${f.vcodec || ''}${f.fps ? ' · ' + f.fps + 'fps' : ''}`, size: est || null });
  }
  if (auds.length) {
    const a = auds.slice().sort((x, y) => sizeOf(y) - sizeOf(x))[0];
    items.push({ id: 'audio', q: '仅音频', d: `${a.ext} · ${a.acodec || ''}`, size: sizeOf(a) || null, badge: '音频' });
  }

  const list = $('#qlist');
  list.innerHTML = '';
  items.forEach((it, i) => {
    const div = document.createElement('div');
    div.className = 'qitem' + (i === 0 ? ' sel' : '');
    div.innerHTML = `
      <input type="radio" name="q" ${i === 0 ? 'checked' : ''}>
      <div class="qmain"><div class="q">${it.q}${it.badge ? `<span class="badge">${it.badge}</span>` : ''}</div><div class="d">${it.d}</div></div>
      <div class="qsize">${it.size ? fmtSize(it.size) : ''}</div>`;
    div.onclick = () => {
      document.querySelectorAll('.qitem').forEach((x) => x.classList.remove('sel'));
      div.classList.add('sel');
      div.querySelector('input').checked = true;
      _choice = it.id;
    };
    list.appendChild(div);
  });
  _choice = 'best';
  $('#loading').style.display = 'none';
  list.style.display = 'flex';
  $('#download').disabled = false;
}

$('#download').onclick = async () => {
  if (!_info) return;
  const selector = await window.api.ytdlpBuildSelector(_choice);
  const safeName = (_info.title || 'video').replace(/[\\/:*?"<>|]+/g, ' ').trim().slice(0, 100);
  const ext = _choice === 'audio' ? 'm4a' : 'mp4';
  const id = await window.api.add({
    url: _url, kind: 'ytdlp', formatSelector: selector,
    dir: _dir, filename: safeName + '.' + ext, title: _info.title, headers: _headers,
  });
  window.api.openProgress(id);
  window.api.qualityClose();
};
$('#cancel').onclick = () => window.api.qualityClose();
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') window.api.qualityClose(); if (e.key === 'Enter' && !$('#download').disabled) $('#download').click(); });
