(() => {
  const CHROME = location.hostname === 'chromewebstore.google.com';
  const FIREFOX = location.hostname === 'addons.mozilla.org';
  if (window.top !== window || !(CHROME || FIREFOX) || !window.chrome || !chrome.webview) return;
  const send = chrome.webview.postMessage.bind(chrome.webview);
  const ru = /^ru/i.test(navigator.language);
  const TEXT = ru
    ? { none: 'Установить в Vela', busy: 'Установка…', done: 'Установлено в Vela' }
    : { none: 'Add to Vela', busy: 'Installing…', done: 'Added to Vela' };
  let state = 'none', asked = null, lastId = null;

  const itemId = () => {
    const m = CHROME
      ? location.pathname.match(/^\/detail\/(?:[^/]+\/)?([a-p]{32})(?:\/|$)/)
      : location.pathname.match(/^\/(?:[\w-]+\/)?(?:firefox|android)\/addon\/([^/]+)\/?$/);
    return m ? decodeURIComponent(m[1]) : null;
  };
  const post = (kind, id) => send(JSON.stringify({ velaExt: kind, id }));

  function originals() {
    if (FIREFOX) return [...document.querySelectorAll('.Addon-install .GetFirefoxButton-button, .Addon-install .AMInstallButton-button')];
    const good = (b) => !b.dataset.vela && b.textContent.trim().length > 2 && !b.closest('[role="dialog"], [role="tablist"], header');
    let box = document.querySelector('h1');
    while (box && box !== document.body && ![...box.querySelectorAll('button')].some(good)) box = box.parentElement;
    return box && box !== document.body ? [...box.querySelectorAll('button')].filter(good).slice(0, 1) : [];
  }
  function paint(b) {
    b.textContent = TEXT[state];
    b.style.opacity = state === 'busy' ? '.6' : '1';
    b.style.background = state === 'done' ? '#1f7a4a' : '#2bb36a';
  }
  function make() {
    const b = document.createElement('button');
    b.type = 'button';
    b.dataset.vela = '1';
    b.style.cssText = 'all:unset;box-sizing:border-box;display:inline-flex;align-items:center;justify-content:center;min-height:40px;padding:0 24px;border-radius:20px;color:#fff;font:600 14px/1.2 "Segoe UI",system-ui,sans-serif;cursor:pointer;white-space:nowrap;transition:opacity .15s,background .15s';
    b.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      const id = itemId();
      if (!e.isTrusted || !id || state === 'busy') return;
      post('install', id);
    });
    paint(b);
    return b;
  }
  function sync() {
    const id = itemId();
    if (id !== lastId) {
      lastId = id;
      state = 'none';
      document.querySelectorAll('button[data-vela]').forEach((b) => b.remove());
      document.querySelectorAll('[data-vela-hidden]').forEach((b) => { b.style.display = ''; delete b.dataset.velaHidden; });
    }
    if (!id) return;
    if (asked !== id) { asked = id; post('query', id); }
    for (const o of originals()) {
      if (o.nextElementSibling?.dataset?.vela) continue;
      o.style.setProperty('display', 'none', 'important');
      o.dataset.velaHidden = '1';
      o.after(make());
    }
  }
  window.addEventListener('vela-ext', (e) => {
    if (!e.detail || e.detail.id !== itemId() || !TEXT[e.detail.state]) return;
    state = e.detail.state;
    document.querySelectorAll('button[data-vela]').forEach(paint);
  });
  let timer = 0;
  const later = () => { if (!timer) timer = setTimeout(() => { timer = 0; sync(); }, 80); };
  const start = () => {
    new MutationObserver(later).observe(document.documentElement, { childList: true, subtree: true });
    addEventListener('popstate', later);
    sync();
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start); else start();
})();
