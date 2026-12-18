(() => {
  const THEMES = ['dark', 'light', 'purple', 'auto'];
  const hex2 = (n) => n.toString(16).padStart(2, '0');
  function read() {
    try { return JSON.parse(localStorage.getItem('vela.settings')) || {}; } catch { return {}; }
  }
  const dark = matchMedia('(prefers-color-scheme: dark)');
  function resolve(t) {
    if (!THEMES.includes(t)) t = 'dark';
    return t === 'auto' ? (dark.matches ? 'dark' : 'light') : t;
  }
  function gray(theme, v) {
    switch (theme) {
      case 'light': {
        const l = 255 - v;
        return `rgb(${l},${l},${Math.min(255, l + 2)})`;
      }
      case 'purple': {
        const l = (v / 255) * 100;
        const s = v < 90 ? 32 : v < 160 ? 18 : 8;
        return `hsl(262 ${s}% ${l.toFixed(1)}%)`;
      }
      default:
        return `rgb(${v},${v},${v})`;
    }
  }
  function apply() {
    const s = read();
    const theme = resolve(s.theme);
    const acc = /^#[0-9a-f]{6}$/i.test(s.accent || '') ? s.accent : (theme === 'purple' && !s.accent ? '#8b5cf6' : '#2bb36a');
    let css = ':root{';
    for (let v = 0; v < 256; v++) css += `--g${hex2(v)}:${gray(theme, v)};`;
    const r = parseInt(acc.slice(1, 3), 16), g = parseInt(acc.slice(3, 5), 16), b = parseInt(acc.slice(5, 7), 16);
    const lift = (c) => Math.min(255, Math.round(c + (255 - c) * 0.15));
    css += `--acc:${acc};--acc-h:rgb(${lift(r)},${lift(g)},${lift(b)});--acc-a:rgba(${r},${g},${b},.2);`;
    css += `color-scheme:${theme === 'light' ? 'light' : 'dark'};}`;
    let el = document.getElementById('vela-theme');
    if (!el) {
      el = document.createElement('style');
      el.id = 'vela-theme';
      document.head ? document.head.prepend(el) : document.documentElement.appendChild(el);
    }
    el.textContent = css;
    document.documentElement.dataset.theme = theme;
    window.VELA_THEME = { theme, accent: acc, bg: theme === 'light' ? [238, 238, 240] : theme === 'purple' ? [16, 13, 22] : [17, 17, 17] };
    window.dispatchEvent(new Event('vela-theme'));
  }
  apply();
  addEventListener('storage', (e) => { if (e.key === 'vela.settings') apply(); });
  dark.addEventListener('change', apply);
  window.applyVelaTheme = apply;
})();
