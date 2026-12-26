// 纯函数工具：资源分类、视频页识别、文件名提取。
// 浏览器里挂到 globalThis.XDMUtil；Node 下可 require 做单元测试。
(function (root) {
  'use strict';

  const VIDEO_EXT = ['mp4', 'webm', 'mkv', 'mov', 'm4v', 'avi', 'flv', 'wmv', '3gp', 'ogv'];
  const AUDIO_EXT = ['mp3', 'm4a', 'flac', 'wav', 'ogg', 'opus', 'aac', 'wma'];
  const ARCHIVE_EXT = ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'iso', 'img', 'cab'];
  const PROGRAM_EXT = ['exe', 'msi', 'msix', 'appx', 'apk', 'dmg', 'pkg', 'deb', 'rpm'];
  const DOC_EXT = ['pdf', 'epub', 'mobi', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'csv', 'rtf'];
  // 流媒体分片 / 字幕：数量大，收集了只会刷屏，一律跳过
  const SEGMENT_EXT = ['ts', 'm4s', 'm4f', 'm4i', 'vtt', 'webvtt'];

  // 与 XDM 后端 ytdlp.rs 的 VIDEO_DOMAINS 对齐（yt-dlp 可解析的视频站）
  const VIDEO_DOMAINS = [
    'youtube.com', 'youtu.be', 'youtube-nocookie.com',
    'bilibili.com', 'bilibili.tv', 'b23.tv',
    'douyin.com', 'iesdouyin.com', 'v.douyin.com',
    'tiktok.com', 'vt.tiktok.com',
    'twitter.com', 'x.com', 't.co',
    'instagram.com', 'facebook.com', 'fb.watch',
    'vimeo.com', 'dailymotion.com', 'twitch.tv',
    'youku.com', 'iqiyi.com', 'v.qq.com', 'weibo.com', 'weibo.cn',
    'xiaohongshu.com', 'xhslink.com', 'kuaishou.com', 'kuaishou.cn',
    'nicovideo.jp', 'niconico.com', 'soundcloud.com', 'bandcamp.com', 'mixcloud.com',
    'reddit.com', 'redd.it', 'pinterest.com', 'pixiv.net', 'ted.com',
    'vk.com', 'ok.ru', 'rutube.ru', 'streamable.com', 'imgur.com', 'giphy.com',
    'tumblr.com', 'linkedin.com', 'snapchat.com',
    'huya.com', 'douyu.com', 'acfun.cn', 'mgtv.com', 'ixigua.com',
    'haokan.baidu.com', 'zhihu.com', 'sohu.com', 'le.com',
  ];
  // 短链域名：任意非根路径都当作视频页
  const SHORT_LINK_HOSTS = ['youtu.be', 'b23.tv', 'v.douyin.com', 'vt.tiktok.com', 'fb.watch', 't.co', 'xhslink.com', 'redd.it'];

  function extOf(url) {
    try {
      const u = new URL(url);
      const seg = u.pathname.split('/').pop() || '';
      const m = /\.([a-z0-9]{1,8})$/i.exec(seg);
      return m ? m[1].toLowerCase() : '';
    } catch (e) {
      return '';
    }
  }

  function decodeSafe(s) {
    try { return decodeURIComponent(s); } catch (e) { return s; }
  }

  function hostOf(url) {
    try { return new URL(url).hostname.toLowerCase(); } catch (e) { return ''; }
  }

  /** 流媒体 CDN 分片（YouTube googlevideo 的 videoplayback 等）：不是完整文件，不能当下载资源 */
  function isStreamChunkUrl(url) {
    const h = hostOf(url);
    return h === 'googlevideo.com' || h.endsWith('.googlevideo.com');
  }

  /** 从 URL 路径取文件名；取不到返回 null */
  function filenameFromUrl(url) {
    try {
      const u = new URL(url);
      let seg = u.pathname.split('/').pop() || '';
      seg = decodeSafe(seg).trim();
      if (!seg || seg === '/') return null;
      seg = seg.replace(/[\\/:*?"<>|\r\n\t]+/g, '_').slice(0, 200);
      return seg || null;
    } catch (e) {
      return null;
    }
  }

  /** 从 Content-Disposition 取文件名（支持 filename* 与 filename="..."） */
  function filenameFromDisposition(cd) {
    if (!cd) return null;
    const s = String(cd);
    let m = /filename\*\s*=\s*([^']*)'[^']*'([^;]+)/i.exec(s);
    if (m) {
      const raw = m[2].trim().replace(/^"|"$/g, '');
      const name = decodeSafe(raw);
      if (name) return name.replace(/[\\/:*?"<>|\r\n\t]+/g, '_').slice(0, 200);
    }
    m = /filename\s*=\s*"([^"]+)"/i.exec(s) || /filename\s*=\s*([^;]+)/i.exec(s);
    if (m) {
      const name = m[1].trim().replace(/^"|"$/g, '');
      if (name) return name.replace(/[\\/:*?"<>|\r\n\t]+/g, '_').slice(0, 200);
    }
    return null;
  }

  /** 取路径里的文件名（Windows / Unix 路径都行） */
  function baseName(p) {
    if (!p) return null;
    const parts = String(p).split(/[\\/]/);
    const n = parts[parts.length - 1];
    return n ? n : null;
  }

  function matchVideoDomain(host) {
    const h = host.replace(/^(www\.|m\.|mobile\.)/, '');
    return VIDEO_DOMAINS.some((d) => h === d || h.endsWith('.' + d));
  }

  /**
   * 是否是「视频站的具体视频页」——交给 XDM 用解析内核（yt-dlp）下载整段视频。
   * 只认具体视频页，不认首页/频道页/搜索结果，避免把普通网页当视频发过去。
   */
  function isVideoPage(url) {
    let u;
    try { u = new URL(url); } catch (e) { return false; }
    if (!/^https?:$/.test(u.protocol)) return false;
    const host = u.hostname.toLowerCase();
    const path = u.pathname || '/';
    if (!matchVideoDomain(host)) return false;
    const h = host.replace(/^(www\.|m\.|mobile\.)/, '');
    // youtu.be 等短链
    if (SHORT_LINK_HOSTS.includes(h)) return path.length > 1 && path !== '/';
    // YouTube（含音乐、Shorts、直播、嵌入）
    if (/(^|\.)youtube\.com$/.test(h) || /(^|\.)youtube-nocookie\.com$/.test(h)) {
      if (h === 'music.youtube.com') return /^\/watch\b/.test(path);
      return /^\/(watch|shorts|live|embed)\b/.test(path);
    }
    if (/(^|\.)bilibili\.com$/.test(h) || /(^|\.)bilibili\.tv$/.test(h)) {
      return /^\/(video|bangumi\/play|medialist|list)\b/.test(path) || /\/video\/[A-Za-z0-9]+/.test(path);
    }
    if (/(^|\.)(twitter|x)\.com$/.test(h)) return /\/status(es)?\//.test(path);
    if (/(^|\.)tiktok\.com$/.test(h)) return /^\/@[^/]+\/video\//.test(path) || /^\/(t|v)\//.test(path);
    if (/(^|\.)douyin\.com$/.test(h)) return /^\/(video|note)\//.test(path) || /^\/\d{6,}/.test(path);
    if (/(^|\.)instagram\.com$/.test(h)) return /^\/(p|reel|reels|tv)\//.test(path);
    if (/(^|\.)vimeo\.com$/.test(h)) return /^\/\d+/.test(path) || /^\/channels\/[^/]+\/\d+/.test(path);
    if (/(^|\.)twitch\.tv$/.test(h)) return /^\/videos\/\d+/.test(path);
    if (/(^|\.)v\.qq\.com$/.test(h)) return /^\/x\/page\//.test(path) || /\/cover\//.test(path);
    if (/(^|\.)iqiyi\.com$/.test(h)) return /^\/v_[a-z0-9]+/i.test(path);
    if (/(^|\.)youku\.com$/.test(h)) return /^\/v_show\//.test(path);
    if (/(^|\.)weibo\.(com|cn)$/.test(h)) return /^\/(tv|status)\//.test(path);
    if (/(^|\.)xiaohongshu\.com$/.test(h)) return /^\/(explore|discovery\/item)\//.test(path);
    if (/(^|\.)kuaishou\.(com|cn)$/.test(h)) return /^\/short-video\//.test(path);
    if (/(^|\.)mgtv\.com$/.test(h)) return /^\/b\/\d+/.test(path);
    if (/(^|\.)ixigua\.com$/.test(h)) return /^\/\d{6,}/.test(path);
    if (/(^|\.)acfun\.cn$/.test(h)) return /^\/v\/ac\d+/i.test(path);
    if (/(^|\.)zhihu\.com$/.test(h)) return /^\/zvideo\//.test(path);
    return path.length > 1 && !/^\/(home|index|explore|feed|login|search|watch|trending)\/?$/i.test(path);
  }

  /** 整理页面标题：去掉 “ - YouTube” 这类站点后缀与非法文件名字符 */
  function cleanPageTitle(title) {
    let s = String(title || '').trim();
    if (!s) return null;
    s = s.replace(/\s*[-–—|·]\s*(YouTube(?: Music)?|Bilibili|哔哩哔哩|TikTok|抖音|Twitter|X|Vimeo|Twitch|Dailymotion|Weibo|微博|Instagram|Facebook|小红书|快手|爱奇艺|优酷|腾讯视频|西瓜视频|AcFun|SoundCloud)\s*$/i, '');
    s = s.replace(/[\\/:*?"<>|\r\n\t]+/g, '_').trim().slice(0, 120);
    return s || null;
  }

  /**
   * 判断一个响应是否值得收集。
   * 返回 null（不收集）或 { kind: null|'hls'|'dash', type: 'stream'|'video'|'audio'|'archive'|'program'|'doc' }
   */
  function classify(url, mime) {
    const u = String(url || '');
    if (!/^https?:\/\//i.test(u)) return null;
    if (isStreamChunkUrl(u)) return null;
    const ext = extOf(u);
    const m = String(mime || '').toLowerCase().split(';')[0].trim();

    // 流媒体清单
    if (ext === 'm3u8' || m.includes('mpegurl')) return { kind: 'hls', type: 'stream' };
    if (ext === 'mpd' || m.includes('dash+xml')) return { kind: 'dash', type: 'stream' };

    // 分片噪音直接放过
    if (SEGMENT_EXT.includes(ext)) return null;
    if (m === 'video/mp2t' || m.includes('iso.segment')) return null;

    if (VIDEO_EXT.includes(ext) || /^video\//.test(m)) return { kind: null, type: 'video' };
    if (AUDIO_EXT.includes(ext) || /^audio\//.test(m)) return { kind: null, type: 'audio' };
    if (ARCHIVE_EXT.includes(ext) || /zip|rar|7z|gzip|x-tar|compressed/.test(m)) return { kind: null, type: 'archive' };
    if (PROGRAM_EXT.includes(ext) || /msdownload|msi|android\.package|x-msix|apple\.diskimage|debian\.package|x-rpm/.test(m)) return { kind: null, type: 'program' };
    if (DOC_EXT.includes(ext) || m === 'application/pdf' || m.includes('epub')) return { kind: null, type: 'doc' };
    return null;
  }

  /** 给弹层列表用的类型文案 */
  function kindLabel(kind, type) {
    if (kind === 'hls') return 'HLS';
    if (kind === 'dash') return 'DASH';
    if (kind === 'ytdlp') return '视频页';
    if (type === 'page') return '视频页';
    const map = { stream: '流媒体', video: '视频', audio: '音频', archive: '压缩包', program: '程序', doc: '文档' };
    return map[type] || '文件';
  }

  const api = {
    extOf, filenameFromUrl, filenameFromDisposition, baseName, hostOf,
    isStreamChunkUrl, isVideoPage, matchVideoDomain, cleanPageTitle,
    classify, kindLabel, VIDEO_DOMAINS,
  };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  root.XDMUtil = api;
})(typeof globalThis !== 'undefined' ? globalThis : self);