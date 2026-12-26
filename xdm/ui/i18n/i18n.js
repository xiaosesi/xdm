// i18n 运行时：供各渲染窗口使用。
// 用法：
//   <script src="../i18n/zh-CN.js"></script> ... 三个语言包
//   <script src="../i18n/i18n.js"></script>
//   页面里给元素加 data-i18n="key"，或在 JS 里调用 t('key')
(function () {
  let currentLang = 'zh-CN';
  let dict = {};

  function setLang(lang) {
    if (window.I18N && window.I18N[lang]) {
      currentLang = lang;
      dict = window.I18N[lang];
    } else {
      currentLang = 'zh-CN';
      dict = (window.I18N && window.I18N['zh-CN']) || {};
    }
  }

  // 翻译函数：找不到 key 时回退显示 key 本身（方便发现遗漏）
  window.t = function (key, fallback) {
    return (dict && dict[key] !== undefined) ? dict[key] : (fallback !== undefined ? fallback : key);
  };
  window.getLang = function () { return currentLang; };

  // 把页面里所有 data-i18n 元素替换成对应语言文本
  window.applyI18n = function (root) {
    (root || document).querySelectorAll('[data-i18n]').forEach(function (el) {
      const key = el.getAttribute('data-i18n');
      const txt = window.t(key);
      // data-i18n-attr 指定要翻译的属性（如 placeholder），否则改 textContent
      const attr = el.getAttribute('data-i18n-attr');
      if (attr) el.setAttribute(attr, txt);
      else el.textContent = txt;
    });
  };

  // 初始化：从主进程取当前语言，设置后应用
  window.initI18n = async function () {
    try {
      let lang = window.__lang || 'zh-CN';
      if (window.api && window.api.getSettings) {
        const s = await window.api.getSettings();
        if (s && s.lang) lang = s.lang;
      }
      setLang(lang);
    } catch (e) { setLang('zh-CN'); }
    window.applyI18n(document);
    return currentLang;
  };

  // 允许主进程直接注入语言（某些窗口用 __lang 全局变量）
  if (window.__lang) setLang(window.__lang);
})();
