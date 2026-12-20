(() => {
  const THEMES = {
    dark: { name: 'Тёмная', acc: '#2bb36a' },
    oled: { name: 'Чёрная', acc: '#2bb36a', black: true },
    graphite: { name: 'Графит', acc: '#5b9cf6', h: 215, s: [14, 10, 6] },
    ocean: { name: 'Океан', acc: '#38a3f0', h: 208, s: [42, 24, 12] },
    forest: { name: 'Лес', acc: '#3fbf7f', h: 150, s: [26, 16, 8] },
    purple: { name: 'Фиолетовая', acc: '#8b5cf6', h: 262, s: [32, 18, 8] },
    cherry: { name: 'Вишня', acc: '#f0567a', h: 342, s: [30, 18, 8] },
    coffee: { name: 'Кофе', acc: '#d08a4e', h: 26, s: [28, 18, 10] },
    light: { name: 'Светлая', acc: '#2bb36a', light: true, h: 240, s: [6, 3, 2] },
    sand: { name: 'Песочная', acc: '#b7793a', light: true, dim: 4, h: 37, s: [46, 22, 24] },
    mint: { name: 'Мята', acc: '#1f9d75', light: true, dim: 3, h: 156, s: [30, 14, 16] },
    rose: { name: 'Роза', acc: '#d9527a', light: true, dim: 3, h: 345, s: [44, 14, 16] },
  };
  const hex2 = (n) => n.toString(16).padStart(2, '0');
  function read() {
    try { return JSON.parse(localStorage.getItem('vela.settings')) || {}; } catch { return {}; }
  }
  const dark = matchMedia('(prefers-color-scheme: dark)');
  function resolve(t) {
    if (t === 'auto') return dark.matches ? 'dark' : 'light';
    return THEMES[t] ? t : 'dark';
  }
  function hsl(h, s, l) {
    s /= 100; l /= 100;
    const a = s * Math.min(l, 1 - l);
    const f = (n) => { const k = (n + h / 30) % 12; return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)))); };
    return [f(0), f(8), f(4)];
  }
  function gray(id, v) {
    const t = THEMES[id];
    if (t.black) {
      const k = v <= 17 ? 0 : Math.round((v - 17) * 255 / 238);
      return [k, k, k];
    }
    if (t.h == null) return [v, v, v];
    const s = v < 90 ? t.s[0] : v < 160 ? t.s[1] : t.s[2];
    const l = t.light ? (100 - (t.dim || 0)) * (1 - v / 255) : (v / 255) * 100;
    return hsl(t.h, s, l);
  }
  const rgb = (c) => `rgb(${c[0]},${c[1]},${c[2]})`;
  function apply() {
    const s = read();
    const theme = resolve(s.theme);
    const t = THEMES[theme];
    const acc = /^#[0-9a-f]{6}$/i.test(s.accent || '') ? s.accent : t.acc;
    let css = ':root{';
    for (let v = 0; v < 256; v++) css += `--g${hex2(v)}:${rgb(gray(theme, v))};`;
    const r = parseInt(acc.slice(1, 3), 16), g = parseInt(acc.slice(3, 5), 16), b = parseInt(acc.slice(5, 7), 16);
    const lift = (c) => Math.min(255, Math.round(c + (255 - c) * 0.15));
    css += `--acc:${acc};--acc-h:rgb(${lift(r)},${lift(g)},${lift(b)});--acc-a:rgba(${r},${g},${b},.2);`;
    css += `color-scheme:${t.light ? 'light' : 'dark'};}`;
    let el = document.getElementById('vela-theme');
    if (!el) {
      el = document.createElement('style');
      el.id = 'vela-theme';
      document.head ? document.head.prepend(el) : document.documentElement.appendChild(el);
    }
    el.textContent = css;
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.dataset.density = s.density === 'compact' ? 'compact' : 'normal';
    root.dataset.tabs = s.tabShape === 'pill' ? 'pill' : 'classic';
    window.VELA_THEME = { theme, accent: acc, light: !!t.light, bg: gray(theme, 17) };
    window.dispatchEvent(new Event('vela-theme'));
  }
  window.VELA_THEMES = THEMES;
  window.velaShade = (id, v) => rgb(gray(resolve(id), v));
  window.velaThemeAccent = (from, to, acc) => (!acc || acc === THEMES[resolve(from)].acc ? THEMES[resolve(to)].acc : acc);
  apply();
  addEventListener('storage', (e) => { if (e.key === 'vela.settings') apply(); });
  dark.addEventListener('change', apply);
  window.applyVelaTheme = apply;
})();
