(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol) || /(^|\.)tauri\.localhost$/.test(location.hostname) || !window.chrome || !chrome.webview) return;
  const post = (k) => { try { chrome.webview.postMessage(JSON.stringify({ velaMini: k })); } catch {} };
  const ICON = {
    pip: '<rect x="3" y="5" width="18" height="14" rx="2.5"/><rect x="12" y="11" width="7" height="6" rx="1.2" fill="currentColor" stroke="none"/>',
    pin: '<path d="M9 4h6l-1 5 3 3H7l3-3zM12 12v8"/>',
    back: '<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M14 9H9v5M9 9l6 6"/>',
    close: '<path d="M7 7l10 10M17 7L7 17"/>',
    play: '<path d="M8 5.5v13l11-6.5z" fill="currentColor"/>',
    pause: '<rect x="7" y="5.5" width="3.5" height="13" rx="1" fill="currentColor" stroke="none"/><rect x="13.5" y="5.5" width="3.5" height="13" rx="1" fill="currentColor" stroke="none"/>',
    vol: '<path d="M4 9.5h3.5L12 6v12l-4.5-3.5H4z" fill="currentColor"/><path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>',
    mute: '<path d="M4 9.5h3.5L12 6v12l-4.5-3.5H4z" fill="currentColor"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>',
  };
  const svg = (k, s = 18) => `<svg viewBox="0 0 24 24" width="${s}" height="${s}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${ICON[k]}</svg>`;
  const FONT = 'font:600 12.5px/1 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif';

  let video = null, mini = false, hoverHost = null, hoverVideo = null, raf = 0, lastXY = [0, 0];

  const usable = (v) => {
    if (!v.isConnected) return false;
    const r = v.getBoundingClientRect();
    return r.width >= 200 && r.height >= 112 && (v.readyState > 0 || v.currentSrc);
  };
  function videoAt(x, y) {
    let best = null, area = 0;
    for (const v of document.querySelectorAll('video')) {
      const r = v.getBoundingClientRect();
      if (x < r.left || x > r.right || y < r.top || y > r.bottom || !usable(v)) continue;
      if (r.width * r.height > area) { best = v; area = r.width * r.height; }
    }
    return best;
  }

  function hoverButton() {
    if (hoverHost) return hoverHost;
    hoverHost = document.createElement('vela-mini-btn');
    hoverHost.style.cssText = 'all:initial;position:fixed;z-index:2147483647;display:none';
    const sh = hoverHost.attachShadow({ mode: 'closed' });
    sh.innerHTML = `<style>
      b{display:flex;align-items:center;gap:7px;height:32px;padding:0 13px 0 10px;border-radius:16px;background:rgba(17,17,17,.78);color:#fff;${FONT};cursor:pointer;backdrop-filter:blur(10px);border:1px solid rgba(255,255,255,.14);box-shadow:0 6px 20px rgba(0,0,0,.35);transition:background .15s,transform .15s;animation:i .18s ease-out;user-select:none;white-space:nowrap}
      b:hover{background:rgba(34,197,94,.92);transform:translateY(-1px)}
      @keyframes i{from{opacity:0;transform:translateY(-4px)}}
    </style><b>${svg('pip', 16)}<span>Мини-плеер</span></b>`;
    sh.querySelector('b').addEventListener('mousedown', (e) => { e.preventDefault(); e.stopPropagation(); }, true);
    sh.querySelector('b').addEventListener('click', (e) => {
      e.preventDefault(); e.stopPropagation();
      if (hoverVideo) open(hoverVideo);
    }, true);
    document.documentElement.appendChild(hoverHost);
    return hoverHost;
  }
  function placeHover() {
    raf = 0;
    if (mini) return;
    const [x, y] = lastXY;
    const v = videoAt(x, y);
    const h = hoverButton();
    if (!v) { h.style.display = 'none'; hoverVideo = null; return; }
    hoverVideo = v;
    const r = v.getBoundingClientRect();
    h.style.display = 'block';
    h.style.left = Math.max(8, r.left + r.width / 2 - 62) + 'px';
    h.style.top = Math.max(8, r.top + 14) + 'px';
  }
  document.addEventListener('mousemove', (e) => {
    if (mini) return;
    lastXY = [e.clientX, e.clientY];
    if (hoverHost && e.composedPath().includes(hoverHost)) return;
    if (!raf) raf = requestAnimationFrame(placeHover);
  }, { passive: true, capture: true });
  document.addEventListener('mouseleave', () => { if (hoverHost && !mini) hoverHost.style.display = 'none'; });
  let flashT = 0;
  document.addEventListener('play', (e) => {
    const v = e.target;
    if (mini || !(v instanceof HTMLVideoElement) || v.muted && !v.controls && v.loop) return;
    setTimeout(() => {
      if (mini || !usable(v)) return;
      const r = v.getBoundingClientRect();
      if (r.bottom < 0 || r.top > innerHeight) return;
      const h = hoverButton();
      hoverVideo = v;
      h.style.display = 'block';
      h.style.left = Math.max(8, r.left + r.width / 2 - 62) + 'px';
      h.style.top = Math.max(8, r.top + 14) + 'px';
      clearTimeout(flashT);
      flashT = setTimeout(() => { if (!mini) placeHover(); }, 4000);
    }, 300);
  }, true);

  function open(v) {
    video = v;
    v.setAttribute('data-vela-mini', '');
    if (hoverHost) hoverHost.style.display = 'none';
    post('open');
  }

  let style = null, ui = null, sh = null, hideT = 0;
  function build() {
    style = document.createElement('style');
    style.textContent = `
      html.vela-mini, html.vela-mini body { background: #000 !important; overflow: hidden !important; }
      html.vela-mini body * { visibility: hidden !important; }
      html.vela-mini video[data-vela-mini] {
        visibility: visible !important; position: fixed !important; inset: 0 !important; left: 0 !important; top: 0 !important;
        width: 100vw !important; height: 100vh !important; max-width: none !important; max-height: none !important;
        margin: 0 !important; transform: none !important; object-fit: contain !important; background: #000 !important; z-index: 2147483646 !important;
      }`;
    ui = document.createElement('vela-mini');
    ui.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;display:block';
    sh = ui.attachShadow({ mode: 'closed' });
    sh.innerHTML = `<style>
      :host{all:initial}
      .w{position:fixed;inset:0;${FONT};color:#fff;user-select:none;cursor:default}
      .top,.bot{position:absolute;left:0;right:0;display:flex;align-items:center;gap:6px;padding:8px;opacity:0;transition:opacity .2s}
      .top{top:0;background:linear-gradient(rgba(0,0,0,.7),transparent);padding-bottom:22px}
      .bot{bottom:0;flex-direction:column;align-items:stretch;gap:8px;background:linear-gradient(transparent,rgba(0,0,0,.75));padding-top:26px}
      .w.show .top,.w.show .bot,.w.paused .top,.w.paused .bot{opacity:1}
      .t{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;padding-left:4px;font-weight:600;font-size:12.5px;opacity:.92}
      .b{width:30px;height:30px;border-radius:9px;display:grid;place-items:center;background:rgba(255,255,255,.12);color:#fff;border:0;cursor:pointer;flex:none;transition:background .15s}
      .b:hover{background:rgba(255,255,255,.24)}
      .b.on{background:#22c55e;color:#06140b}
      .b.x:hover{background:#ef4444}
      .mid{position:absolute;left:50%;top:50%;width:54px;height:54px;margin:-27px 0 0 -27px;border-radius:50%;display:grid;place-items:center;background:rgba(17,17,17,.6);backdrop-filter:blur(8px);opacity:0;transition:opacity .2s,transform .15s;pointer-events:none}
      .w.show .mid,.w.paused .mid{opacity:1;pointer-events:auto;cursor:pointer}
      .mid:hover{transform:scale(1.06)}
      .row{display:flex;align-items:center;gap:8px}
      .time{font-size:11.5px;font-variant-numeric:tabular-nums;opacity:.85;white-space:nowrap}
      .bar{flex:1;height:14px;display:flex;align-items:center;cursor:pointer}
      .bar i{position:relative;display:block;width:100%;height:4px;border-radius:2px;background:rgba(255,255,255,.25);overflow:hidden}
      .bar i b{position:absolute;left:0;top:0;bottom:0;background:#22c55e;border-radius:2px}
      .bar:hover i{height:6px}
      .rs{position:absolute;right:0;bottom:0;width:16px;height:16px;cursor:nwse-resize}
      .rs::after{content:"";position:absolute;right:4px;bottom:4px;width:7px;height:7px;border-right:2px solid rgba(255,255,255,.6);border-bottom:2px solid rgba(255,255,255,.6);border-radius:0 0 2px 0;opacity:0;transition:opacity .2s}
      .w.show .rs::after{opacity:1}
    </style><div class="w"><div class="top"><span class="t"></span>
      <button class="b" id="pin" title="Закрепить поверх окон">${svg('pin', 16)}</button>
      <button class="b" id="back" title="Вернуть во вкладку">${svg('back', 16)}</button>
      <button class="b x" id="close" title="Закрыть">${svg('close', 16)}</button></div>
      <div class="mid" id="pp"></div>
      <div class="bot"><div class="row"><button class="b" id="mute"></button><span class="time" id="cur">0:00</span><div class="bar" id="bar"><i><b id="fill"></b></i></div><span class="time" id="dur">0:00</span></div></div>
      <div class="rs" id="rs"></div></div>`;
    const w = sh.querySelector('.w');
    const $ = (id) => sh.getElementById(id);
    const btn = (id, fn) => $(id).addEventListener('click', (e) => { e.stopPropagation(); fn(); });
    btn('pin', () => post('pin'));
    btn('back', () => post('back'));
    btn('close', () => post('close'));
    btn('mute', () => { if (video) video.muted = !video.muted; sync(); });
    $('pp').addEventListener('click', (e) => { e.stopPropagation(); toggle(); });
    for (const id of ['pin', 'back', 'close', 'mute', 'pp', 'bar']) $(id).addEventListener('mousedown', (e) => e.stopPropagation());
    $('bar').addEventListener('mousedown', (e) => {
      if (!video || !isFinite(video.duration)) return;
      const r = $('bar').getBoundingClientRect();
      video.currentTime = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * video.duration;
    });
    $('rs').addEventListener('mousedown', (e) => { e.preventDefault(); e.stopPropagation(); post('resize'); });
    let down = null;
    w.addEventListener('mousedown', (e) => { if (e.button === 0) down = [e.clientX, e.clientY]; });
    w.addEventListener('mousemove', (e) => {
      reveal();
      if (down && e.buttons === 1 && Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 4) { down = null; post('drag'); }
    });
    w.addEventListener('mouseup', (e) => {
      if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) <= 4 && !e.composedPath().some((x) => x.classList && (x.classList.contains('top') || x.classList.contains('bot')))) toggle();
      down = null;
    });
    w.addEventListener('dblclick', () => post('back'));
    w.addEventListener('mouseleave', () => { clearTimeout(hideT); w.classList.remove('show'); });
  }
  const fmt = (s) => {
    if (!isFinite(s)) return '0:00';
    s = Math.floor(s);
    const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = String(s % 60).padStart(2, '0');
    return h ? `${h}:${String(m).padStart(2, '0')}:${x}` : `${m}:${x}`;
  };
  function toggle() { if (!video) return; if (video.paused) video.play().catch(() => {}); else video.pause(); sync(); }
  function reveal() {
    if (!sh) return;
    const w = sh.querySelector('.w');
    w.classList.add('show');
    clearTimeout(hideT);
    hideT = setTimeout(() => w.classList.remove('show'), 2200);
  }
  function sync() {
    if (!sh || !video) return;
    const $ = (id) => sh.getElementById(id);
    sh.querySelector('.t').textContent = document.title || location.hostname;
    sh.querySelector('.w').classList.toggle('paused', video.paused);
    $('pp').innerHTML = svg(video.paused ? 'play' : 'pause', 24);
    $('mute').innerHTML = svg(video.muted || video.volume === 0 ? 'mute' : 'vol', 16);
    $('cur').textContent = fmt(video.currentTime);
    $('dur').textContent = fmt(video.duration);
    $('fill').style.width = (isFinite(video.duration) && video.duration ? video.currentTime / video.duration * 100 : 0) + '%';
  }
  const EVENTS = ['play', 'pause', 'timeupdate', 'durationchange', 'volumechange'];

  window.__velaMini = (on, pinned) => {
    if (on) {
      if (!video || !video.isConnected) video = document.querySelector('video[data-vela-mini]') || [...document.querySelectorAll('video')].find(usable) || null;
      if (!video) return;
      video.setAttribute('data-vela-mini', '');
      if (!style) build();
      document.head.appendChild(style);
      document.documentElement.appendChild(ui);
      document.documentElement.classList.add('vela-mini');
      mini = true;
      if (hoverHost) hoverHost.style.display = 'none';
      EVENTS.forEach((e) => video.addEventListener(e, sync));
      window.__velaMiniPin(pinned !== false);
      sync();
      reveal();
    } else {
      mini = false;
      document.documentElement.classList.remove('vela-mini');
      style?.remove();
      ui?.remove();
      if (video) {
        EVENTS.forEach((e) => video.removeEventListener(e, sync));
        video.removeAttribute('data-vela-mini');
      }
    }
  };
  window.__velaMiniPin = (on) => { if (sh) sh.getElementById('pin').classList.toggle('on', !!on); };
  window.__velaMiniPause = () => { if (video) video.pause(); };
})();
