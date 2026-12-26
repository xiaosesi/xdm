'use strict';
const $ = (s) => document.querySelector(s);
let current = {};

const DEFAULTS = {
  defaultConnections: 8, maxConcurrent: 3, maxRateKB: 0,
  hfConnectionCap: 4, hfToken: '', showProgressOnStart: true,
};

function fill(s) {
  current = { ...s };
  $('#connRange').value = s.defaultConnections || 8;
  $('#connVal').textContent = s.defaultConnections || 8;
  $('#maxConcurrent').value = s.maxConcurrent || 3;
  $('#hfCap').value = s.hfConnectionCap != null ? s.hfConnectionCap : 4;
  $('#hfToken').value = s.hfToken || '';
  $('#defaultDir').value = s.defaultDir || '';
  $('#maxRate').value = s.maxRateKB || 0;
  $('#showProgress').checked = s.showProgressOnStart !== false;
  if ($('#autoLaunch')) $('#autoLaunch').checked = !!s.autoLaunch;
  if ($('#usageStats')) $('#usageStats').checked = s.usageStats !== false;
  if ($('#askQuality')) $('#askQuality').checked = s.askVideoQuality !== false;
  $('#tokenWarn').style.display = (s.hfToken || '').trim() ? 'block' : 'none';
  if ($('#langSelect')) $('#langSelect').value = s.lang || 'zh-CN';
  // 代理设置
  if ($('#proxyEnabled')) $('#proxyEnabled').checked = !!s.proxyEnabled;
  if ($('#proxyType')) $('#proxyType').value = s.proxyType || 'http';
  if ($('#proxyHost')) $('#proxyHost').value = s.proxyHost || '';
  if ($('#proxyPort')) $('#proxyPort').value = s.proxyPort || '';
  if ($('#proxyUser')) $('#proxyUser').value = s.proxyUser || '';
  if ($('#proxyPass')) $('#proxyPass').value = s.proxyPass || '';
  if ($('#cookieBrowser')) $('#cookieBrowser').value = s.cookieBrowser || '';
}

window.api.onSettingsLoad((s) => fill(s));
(async () => {
  const s = await window.api.getSettings();
  fill(s);
  // 应用界面语言
  if (window.initI18n) { window.__lang = s.lang || 'zh-CN'; await window.initI18n(); }
})();

// ---------- YouTube 登录状态 ----------
function fmtTime(ms) {
  const d = new Date(ms); const p = (n) => String(n).padStart(2, '0');
  return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
}
async function refreshYt() {
  const el = $('#ytState'); if (!el) return;
  const st = await window.api.ytCookiesStatus();
  if (st && st.saved) {
    el.textContent = '✔ 已保存（' + fmtTime(st.updatedAt) + '）';
    el.style.color = '#1a8a3a';
  } else {
    el.textContent = '未保存';
    el.style.color = '#999';
  }
}
if ($('#ytImport')) {
  refreshYt();
  $('#ytImport').onclick = async () => {
    try {
      const n = await window.api.ytCookiesImport();
      if (n == null) return; // 取消
      await refreshYt();
      alert('导入成功：已保存 ' + n + ' 条 YouTube Cookies，之后下载 YouTube 会自动带上登录状态。');
    } catch (e) {
      alert(String(e && e.message ? e.message : e));
    }
  };
  $('#ytClear').onclick = async () => {
    await window.api.ytCookiesClear().catch(() => {});
    refreshYt();
  };
}

$('#connRange').oninput = () => { $('#connVal').textContent = $('#connRange').value; };
$('#hfToken').oninput = () => { $('#tokenWarn').style.display = $('#hfToken').value.trim() ? 'block' : 'none'; };

$('#browseDir').onclick = async () => {
  const d = await window.api.settingsChooseDir();
  if (d) $('#defaultDir').value = d;
};

function collect() {
  return {
    defaultConnections: Math.max(1, Math.min(parseInt($('#connRange').value) || 8, 64)),
    maxConcurrent: Math.max(1, Math.min(parseInt($('#maxConcurrent').value) || 3, 20)),
    hfConnectionCap: Math.max(0, Math.min(parseInt($('#hfCap').value) || 0, 64)),
    hfToken: $('#hfToken').value.trim(),
    defaultDir: $('#defaultDir').value,
    maxRateKB: Math.max(0, parseInt($('#maxRate').value) || 0),
    showProgressOnStart: $('#showProgress').checked,
    autoLaunch: $('#autoLaunch') ? $('#autoLaunch').checked : false,
    usageStats: $('#usageStats') ? $('#usageStats').checked : true,
    askVideoQuality: $('#askQuality') ? $('#askQuality').checked : true,
    lang: $('#langSelect') ? $('#langSelect').value : 'zh-CN',
    proxyEnabled: $('#proxyEnabled') ? $('#proxyEnabled').checked : false,
    proxyType: $('#proxyType') ? $('#proxyType').value : 'http',
    proxyHost: $('#proxyHost') ? $('#proxyHost').value.trim() : '',
    proxyPort: $('#proxyPort') ? ($('#proxyPort').value.trim()) : '',
    proxyUser: $('#proxyUser') ? $('#proxyUser').value.trim() : '',
    proxyPass: $('#proxyPass') ? $('#proxyPass').value : '',
    cookieBrowser: $('#cookieBrowser') ? $('#cookieBrowser').value : '',
  };
}

$('#save').onclick = async () => {
  const newSettings = collect();
  const langChanged = current && current.lang && current.lang !== newSettings.lang;
  await window.api.saveSettings(newSettings);
  if (langChanged) {
    // 语言变了，提示重启
    const msg = (window.t ? window.t('set_restart_hint') : '语言更改将在重启后生效');
    alert(msg);
  }
  window.api.settingsClose();
};
$('#cancel').onclick = () => window.api.settingsClose();
$('#reset').onclick = () => fill({ ...current, ...DEFAULTS });

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') window.api.settingsClose();
  if (e.key === 'Enter' && e.ctrlKey) $('#save').click();
});
