(() => {
  if (window !== window.top || window.__velaTrInit) return;
  if (!/^https?:$/.test(location.protocol) || location.hostname === 'tauri.localhost') return;
  window.__velaTrInit = true;

  let cfg = __VELA_CFG__;
  const send = (m) => { try { window.chrome.webview.postMessage(JSON.stringify(m)); } catch {} };
  let seq = 0;
  const pending = new Map();
  function tr(texts, to) {
    return new Promise((res) => {
      const id = ++seq;
      pending.set(id, res);
      send({ velaTr: id, texts: texts.map((t) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')), to });
      setTimeout(() => { if (pending.delete(id)) res(null); }, 20000);
    });
  }
  const ENT = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' };
  const decode = (s) => s.replace(/&(#x?[0-9a-f]+|[a-z]+);/gi, (m, e) => (e[0] === '#'
    ? String.fromCodePoint(e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : +e.slice(1)) : ENT[e.toLowerCase()] ?? m));
  window.__velaTrDone = (id, r) => {
    const f = pending.get(id);
    if (!f) return;
    pending.delete(id);
    if (r && r.texts) r.texts = r.texts.map((t) => decode(String(t)));
    f(r);
  };
  window.__velaCfg = (c) => { cfg = c; if (!cfg.sel) hideBubble(); };

  const name = (l) => { try { return new Intl.DisplayNames([cfg.ui || 'ru'], { type: 'language' }).of(l); } catch { return l || '?'; } };

  const SKIP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEXTAREA', 'CODE', 'PRE', 'KBD', 'SAMP', 'VAR', 'SVG', 'MATH', 'SELECT', 'OPTION', 'INPUT', 'TEMPLATE', 'IFRAME', 'CANVAS']);
  const LETTER = /\p{L}/u;
  const orig = new Map();
  const done = new WeakSet();
  let active = false, lang = 'ru', observer = null, queue = [], timer = 0;

  function skip(el) {
    for (let e = el; e && e !== document.body; e = e.parentElement) {
      if (SKIP.has(e.tagName) || e.isContentEditable || e.getAttribute('translate') === 'no' ||
          e.classList?.contains('notranslate') || e.id === '__vela_tr') return true;
    }
    return false;
  }
  function collect(root) {
    const out = [];
    if (!root) return out;
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: (n) => (!done.has(n) && n.nodeValue.trim().length > 1 && LETTER.test(n.nodeValue) && !skip(n.parentElement)
        ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT),
    });
    for (let n; (n = w.nextNode()) && out.length < 6000;) out.push(n);
    return out;
  }
  function byVisibility(nodes) {
    const vis = [], rest = [];
    const h = innerHeight;
    for (const n of nodes) {
      const r = n.parentElement.getBoundingClientRect();
      (r.bottom > -50 && r.top < h + 300 ? vis : rest).push(n);
    }
    return vis.concat(rest);
  }
  async function run(nodes) {
    const chunks = [];
    for (let i = 0; i < nodes.length; i += 50) chunks.push(nodes.slice(i, i + 50));
    let k = 0;
    const worker = async () => {
      while (active && k < chunks.length) {
        const c = chunks[k++];
        c.forEach((n) => done.add(n));
        const r = await tr(c.map((n) => n.nodeValue.trim()), lang);
        if (!r || !active) continue;
        c.forEach((n, i) => {
          const t = r.texts[i];
          if (t == null) return;
          if (!orig.has(n)) orig.set(n, n.nodeValue);
          const m = n.nodeValue.match(/^(\s*)[\s\S]*?(\s*)$/);
          n.nodeValue = m[1] + t + m[2];
        });
      }
    };
    await Promise.all([worker(), worker(), worker()]);
  }
  window.__velaTranslatePage = async (to) => {
    if (active && to === lang) return;
    if (active) window.__velaRestore();
    lang = to; active = true;
    run(byVisibility(collect(document.body)));
    observer = new MutationObserver((list) => {
      for (const m of list) for (const n of m.addedNodes) queue.push(n);
      clearTimeout(timer);
      timer = setTimeout(() => {
        const nodes = [];
        for (const n of queue.splice(0)) {
          if (n.nodeType === 3) { if (!done.has(n) && LETTER.test(n.nodeValue) && n.parentElement && !skip(n.parentElement)) nodes.push(n); }
          else if (n.nodeType === 1 && n.isConnected) nodes.push(...collect(n));
        }
        if (nodes.length) run(nodes);
      }, 400);
    });
    observer.observe(document.body, { childList: true, subtree: true });
  };
  window.__velaRestore = () => {
    active = false;
    observer?.disconnect(); observer = null; queue = [];
    for (const [n, t] of orig) n.nodeValue = t;
    orig.clear();
  };

  let host = null, box = null, reqId = 0;
  function bubble() {
    if (host) return;
    host = document.createElement('div');
    host.id = '__vela_tr';
    host.style.cssText = 'position:fixed;z-index:2147483647;left:0;top:0;width:0;height:0';
    const sh = host.attachShadow({ mode: 'closed' });
    sh.innerHTML = `<style>
      .b{position:fixed;max-width:380px;min-width:180px;background:#1c1c1c;color:#eee;border:1px solid #2e2e2e;border-radius:12px;
        box-shadow:0 12px 32px rgba(0,0,0,.45);font:13.5px/1.5 Onest,"Segoe UI",system-ui,sans-serif;padding:10px 12px 11px;
        animation:in .16s cubic-bezier(.2,.8,.2,1);text-align:left;letter-spacing:normal}
      @keyframes in{from{opacity:0;transform:translateY(-4px)}}
      .h{display:flex;align-items:center;gap:8px;font-size:11px;color:#8a8a8a;margin-bottom:5px;text-transform:uppercase;letter-spacing:.04em}
      .h i{width:6px;height:6px;border-radius:50%;background:#2bb36a}
      .h span{flex:1}
      .t{white-space:pre-wrap;word-break:break-word;max-height:260px;overflow:auto;user-select:text}
      .t.wait{color:#777}
      button{all:unset;cursor:default;width:22px;height:22px;border-radius:6px;display:grid;place-items:center;color:#888}
      button:hover{background:#2c2c2c;color:#fff}
      svg{width:14px;height:14px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
    </style><div class="b"><div class="h"><i></i><span></span>
      <button class="cp" title="${cfg.ui === 'en' ? 'Copy' : 'Копировать'}"><svg viewBox="0 0 24 24"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/></svg></button>
      <button class="x" title="${cfg.ui === 'en' ? 'Close' : 'Закрыть'}"><svg viewBox="0 0 24 24"><path d="M7 7l10 10M17 7L7 17"/></svg></button></div><div class="t"></div></div>`;
    box = sh.querySelector('.b');
    sh.querySelector('.x').addEventListener('click', hideBubble);
    sh.querySelector('.cp').addEventListener('click', () => navigator.clipboard?.writeText(sh.querySelector('.t').textContent));
    box.addEventListener('mousedown', (e) => e.stopPropagation());
    box.addEventListener('mouseup', (e) => e.stopPropagation());
    document.documentElement.appendChild(host);
  }
  function hideBubble() { reqId++; host?.remove(); host = box = null; }
  function place(rect) {
    const w = Math.min(380, innerWidth - 16);
    box.style.maxWidth = w + 'px';
    const bw = box.offsetWidth, bh = box.offsetHeight;
    let x = rect.left + rect.width / 2 - bw / 2;
    x = Math.max(8, Math.min(x, innerWidth - bw - 8));
    let y = rect.bottom + 10;
    if (y + bh > innerHeight - 8) y = Math.max(8, rect.top - bh - 10);
    box.style.left = x + 'px';
    box.style.top = y + 'px';
  }
  async function onSelect() {
    if (!cfg.sel) return;
    const s = getSelection();
    const text = s && s.rangeCount ? s.toString().trim() : '';
    if (!text || text.length > 1500 || !LETTER.test(text)) return;
    const a = document.activeElement;
    if (a && (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA' || a.isContentEditable)) return;
    const rect = s.getRangeAt(0).getBoundingClientRect();
    if (!rect.width && !rect.height) return;
    const id = ++reqId;
    const r = await tr([text], cfg.lang);
    if (id !== reqId || !r || !r.texts?.[0]) return;
    if (r.lang && r.lang.split('-')[0] === cfg.lang.split('-')[0]) return;
    if (r.texts[0].trim().toLowerCase() === text.toLowerCase()) return;
    bubble();
    const sh = box.getRootNode();
    sh.querySelector('.h span').textContent = `${name(r.lang)} → ${name(cfg.lang)}`;
    sh.querySelector('.t').textContent = r.texts[0];
    place(rect);
  }
  document.addEventListener('mouseup', (e) => {
    if (e.button !== 0) return;
    setTimeout(onSelect, 10);
  }, true);
  document.addEventListener('mousedown', () => { if (host) hideBubble(); }, true);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') hideBubble(); }, true);
  addEventListener('scroll', () => { if (host) hideBubble(); }, { passive: true, capture: true });
})();
