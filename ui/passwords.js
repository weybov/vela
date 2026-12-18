(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol) || /(^|\.)tauri\.localhost$/.test(location.hostname) || !window.chrome || !chrome.webview) return;
  const post = (o) => { try { chrome.webview.postMessage(JSON.stringify(o)); } catch {} };
  let creds = null, asked = false, host = null, lastSent = '';

  const shown = (el) => {
    if (!el.isConnected || el.disabled || el.readOnly) return false;
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    const s = getComputedStyle(el);
    return s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity !== 0;
  };
  const pwFields = () => [...document.querySelectorAll('input[type=password]')].filter(shown);
  function userFor(pw) {
    const scope = pw.form || document;
    let best = null;
    for (const i of scope.querySelectorAll('input')) {
      if (i === pw) break;
      if (!shown(i)) continue;
      const t = (i.type || 'text').toLowerCase();
      if (t === 'text' || t === 'email' || t === 'tel') best = i;
    }
    return best;
  }
  function setVal(el, v) {
    const d = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
    el.focus();
    d.set.call(el, v);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  function fill(c, pw) {
    pw = pw || pwFields()[0];
    if (!pw) return;
    const u = userFor(pw);
    if (u && c.u) setVal(u, c.u);
    setVal(pw, c.p);
    lastSent = c.u + '\n' + c.p;
    post({ velaPw: 'used', u: c.u });
    closeMenu();
  }

  function closeMenu() { if (host) { host.remove(); host = null; } }
  function openMenu(field) {
    if (!creds || !creds.length) return;
    closeMenu();
    const r = field.getBoundingClientRect();
    host = document.createElement('vela-pw');
    host.style.cssText = `all:initial;position:fixed;z-index:2147483647;left:${Math.max(4, r.left)}px;top:${r.bottom + 4}px`;
    const sh = host.attachShadow({ mode: 'closed' });
    const dark = !matchMedia('(prefers-color-scheme: light)').matches;
    sh.innerHTML = `<style>
      .m{min-width:${Math.max(220, r.width)}px;max-width:360px;background:${dark ? '#1c1c1c' : '#fff'};color:${dark ? '#eee' : '#111'};border:1px solid ${dark ? '#333' : '#ddd'};border-radius:10px;padding:4px;box-shadow:0 10px 30px #0006;font:13px system-ui,sans-serif;animation:i .14s ease-out}
      @keyframes i{from{opacity:0;transform:translateY(-4px)}}
      .h{font-size:11px;opacity:.6;padding:6px 10px 4px;display:flex;align-items:center;gap:6px}
      .h svg{width:13px;height:13px}
      .r{display:flex;align-items:center;gap:10px;padding:8px 10px;border-radius:7px;cursor:pointer}
      .r:hover{background:${dark ? '#2a2a2a' : '#f0f0f0'}}
      .a{width:26px;height:26px;border-radius:50%;background:#2bb36a;color:#fff;display:grid;place-items:center;font-weight:600;flex:none}
      .t{overflow:hidden}.u{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.p{opacity:.55;font-size:11px;letter-spacing:1px}
    </style><div class="m"><div class="h"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/></svg>Vela · сохранённые пароли</div></div>`;
    const m = sh.querySelector('.m');
    creds.forEach((c) => {
      const row = document.createElement('div');
      row.className = 'r';
      const name = c.u || '(без имени)';
      row.innerHTML = '<div class="a"></div><div class="t"><div class="u"></div><div class="p">••••••••</div></div>';
      row.querySelector('.a').textContent = name.charAt(0).toUpperCase();
      row.querySelector('.u').textContent = name;
      row.addEventListener('mousedown', (e) => { e.preventDefault(); fill(c, field.type === 'password' ? field : null); });
      m.appendChild(row);
    });
    document.documentElement.appendChild(host);
  }

  window.__velaPwFill = (origin, list) => {
    if (origin !== location.origin || !Array.isArray(list)) return;
    creds = list;
    const pw = pwFields()[0];
    if (pw && !pw.value && list.length === 1) fill(list[0], pw);
  };

  function scan() {
    if (!asked && pwFields().length) { asked = true; post({ velaPw: 'query' }); }
  }
  function capture() {
    const fields = pwFields().filter((f) => f.value);
    if (!fields.length) return;
    const pw = fields.length >= 3 ? fields[1] : fields[0];
    const u = userFor(pw);
    const user = u ? u.value.trim() : '';
    const key = user + '\n' + pw.value;
    if (key === lastSent) return;
    lastSent = key;
    post({ velaPw: 'save', u: user, p: pw.value });
  }

  document.addEventListener('focusin', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !creds || !creds.length) return;
    if (t.type === 'password' || (pwFields().length && userFor(pwFields()[0]) === t)) openMenu(t);
  }, true);
  document.addEventListener('focusout', () => setTimeout(() => { if (host && !document.activeElement?.matches?.('input')) closeMenu(); }, 120), true);
  document.addEventListener('mousedown', (e) => { if (host && e.target !== host) closeMenu(); }, true);
  addEventListener('scroll', closeMenu, true);
  addEventListener('resize', closeMenu);
  document.addEventListener('submit', capture, true);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement) setTimeout(capture, 0);
    if (e.key === 'Escape') closeMenu();
  }, true);
  document.addEventListener('click', (e) => {
    const b = e.target.closest && e.target.closest('button, input[type=submit], [role=button]');
    if (b && pwFields().some((f) => f.value)) setTimeout(capture, 0);
  }, true);
  addEventListener('pagehide', capture);

  const start = () => {
    scan();
    if (asked) return;
    let pending = false;
    const mo = new MutationObserver(() => {
      if (pending) return;
      pending = true;
      setTimeout(() => { pending = false; scan(); if (asked) mo.disconnect(); }, 400);
    });
    mo.observe(document.documentElement, { childList: true, subtree: true });
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
  else start();
})();
