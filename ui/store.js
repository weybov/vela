const Store = {
  get(key, fallback) {
    try {
      const v = JSON.parse(localStorage.getItem('vela.' + key));
      return v ?? fallback;
    } catch {
      return fallback;
    }
  },
  set(key, value) {
    localStorage.setItem('vela.' + key, JSON.stringify(value));
  },
  onChange(key, fn) {
    window.addEventListener('storage', (e) => { if (e.key === 'vela.' + key) fn(); });
  },
};

const SETTINGS_DEFAULT = {
  search: 'yandex', bar: 'all', suggest: true,
  trLang: 'ru', trSel: true,
  theme: 'dark', accent: '#2bb36a',
  autoUpdate: true,
  pwSave: true, pwFill: true,
  tabSleep: 15,
  density: 'normal', tabShape: 'classic', showHome: true, zoom: 100, siteScheme: 'system',
  homeClock: true, homeDate: true, homeTiles: true, homeBg: 'none',
  mail: 'yandex',
  lang: 'auto',
};
function settings() {
  const s = Object.assign({}, SETTINGS_DEFAULT, Store.get('settings', {}));
  if (s.bar === true) s.bar = 'all';
  if (s.bar === false) s.bar = 'never';
  return s;
}

function uiLang() {
  const l = settings().lang;
  if (l === 'ru' || l === 'en') return l;
  return /^(ru|uk|be|kk)/i.test(navigator.language) ? 'ru' : 'en';
}
const TR_LANGS = ['ru', 'en', 'uk', 'be', 'kk', 'de', 'fr', 'es', 'it', 'pt', 'pl', 'tr', 'zh-CN', 'ja', 'ko', 'ar', 'nl', 'sv', 'cs', 'fi', 'hi', 'id', 'vi', 'th', 'he', 'el', 'uz', 'hy', 'ka', 'az'];
const nativeName = (l) => { try { const n = new Intl.DisplayNames([l], { type: 'language' }).of(l); return n.charAt(0).toUpperCase() + n.slice(1); } catch { return ''; } };
const langName = (code) => { try { const n = new Intl.DisplayNames([uiLang()], { type: 'language' }).of(code); return n.charAt(0).toUpperCase() + n.slice(1); } catch { return code; } };

const SEARCH_ENGINES = {
  yandex: { name: 'Яндекс', url: 'https://yandex.ru/search/', param: 'text', host: 'ya.ru' },
  google: { name: 'Google', url: 'https://www.google.com/search', param: 'q', host: 'google.com' },
  duckduckgo: { name: 'DuckDuckGo', url: 'https://duckduckgo.com/', param: 'q', host: 'duckduckgo.com' },
  bing: { name: 'Bing', url: 'https://www.bing.com/search', param: 'q', host: 'bing.com' },
};

const favService = (host, size = 32) =>
  `https://favicon.yandex.net/favicon/v2/${encodeURIComponent(host)}?size=${size}`;

const hostOf = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };

function fmtBytes(n) {
  if (!(n > 0)) return '0 Б';
  const u = ['Б', 'КБ', 'МБ', 'ГБ', 'ТБ'];
  const i = Math.min(u.length - 1, Math.floor(Math.log(n) / Math.log(1024)));
  const v = n / 1024 ** i;
  return (v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)).toString().replace('.', ',') + ' ' + u[i];
}

const escHtml = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
