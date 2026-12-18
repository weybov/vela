const VelaImport = (() => {
  const css = `
  .imp { display: flex; flex-direction: column; gap: 10px; }
  .imp-list { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; }
  .imp-src { display: flex; align-items: center; gap: 12px; padding: 14px; border-radius: 14px; background: var(--g18); border: 1px solid var(--g24); cursor: default; transition: background-color .15s, border-color .15s, transform .15s; text-align: left; font: inherit; color: inherit; }
  .imp-src:hover { background: var(--g1f); border-color: var(--g33); transform: translateY(-1px); }
  .imp-src.on { border-color: var(--acc); box-shadow: 0 0 0 3px var(--acc-a); background: var(--g1c); }
  .imp-src img { width: 32px; height: 32px; border-radius: 8px; flex: none; }
  .imp-src .t { font-size: 13.5px; font-weight: 600; }
  .imp-src .s { font-size: 11.5px; color: var(--g77); margin-top: 2px; }
  .imp-empty { padding: 18px; border-radius: 14px; background: var(--g16); color: var(--g88); font-size: 13px; line-height: 1.55; }
  .imp-what { display: flex; flex-wrap: wrap; gap: 8px; }
  .imp-chk { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 14px 0 10px; border-radius: 10px; background: var(--g18); border: 1px solid var(--g26); font-size: 13px; color: var(--gcc); cursor: default; user-select: none; transition: background-color .15s, border-color .15s; }
  .imp-chk i { width: 18px; height: 18px; border-radius: 5px; border: 1.5px solid var(--g55); display: grid; place-items: center; transition: background-color .15s, border-color .15s; }
  .imp-chk i svg { width: 12px; height: 12px; stroke: #fff; stroke-width: 3; fill: none; opacity: 0; }
  .imp-chk.on { border-color: var(--acc); color: var(--gff); }
  .imp-chk.on i { background: var(--acc); border-color: var(--acc); }
  .imp-chk.on i svg { opacity: 1; }
  .imp-go { display: flex; align-items: center; gap: 12px; }
  .imp-run { height: 40px; padding: 0 20px; border-radius: 10px; border: 0; background: var(--acc); color: #fff; font: inherit; font-size: 13.5px; font-weight: 600; cursor: default; transition: background-color .15s, opacity .15s; }
  .imp-run:hover { background: var(--acc-h); }
  .imp-run:disabled { opacity: .5; }
  .imp-hint { font-size: 12px; color: var(--g77); }
  .imp-spin { width: 16px; height: 16px; border-radius: 50%; border: 2px solid var(--g44); border-top-color: var(--acc); animation: impspin .7s linear infinite; }
  @keyframes impspin { to { transform: rotate(360deg); } }
  .imp-res { padding: 14px 16px; border-radius: 14px; background: var(--acc-a); display: flex; flex-direction: column; gap: 6px; animation: impin .3s ease-out; }
  @keyframes impin { from { opacity: 0; transform: translateY(6px); } }
  .imp-res .h { display: flex; align-items: center; gap: 8px; font-weight: 600; color: var(--acc); font-size: 14px; }
  .imp-res .h svg { width: 18px; height: 18px; stroke: currentColor; stroke-width: 2.4; fill: none; }
  .imp-res .l { font-size: 13px; color: var(--gdd); }
  .imp-note { font-size: 12.5px; color: #f5b14a; background: #f5a62314; padding: 10px 12px; border-radius: 10px; line-height: 1.5; }
  .imp-err { font-size: 12.5px; color: #ff8a80; background: #ff8a8014; padding: 10px 12px; border-radius: 10px; }`;
  const CK = '<svg viewBox="0 0 24 24"><path d="M5 12l5 5 9-10"/></svg>';
  const plural = (n, a, b, c) => { const m = n % 10, h = n % 100; return m === 1 && h !== 11 ? a : m >= 2 && m <= 4 && (h < 10 || h >= 20) ? b : c; };

  function merge(res) {
    let addedBm = 0, addedHist = 0;
    if (res.bookmarks && res.bookmarks.length) {
      const bms = Store.get('bookmarks', []);
      const have = new Set(bms.flatMap((b) => (b.folder ? b.items.map((x) => x.u) : [b.u])));
      for (const b of res.bookmarks) {
        if (b.folder) {
          const items = b.items.filter((x) => !have.has(x.u));
          items.forEach((x) => have.add(x.u));
          if (!items.length) continue;
          const same = bms.find((x) => x.folder && x.t === b.t);
          if (same) same.items.push(...items);
          else bms.push({ ...b, items });
          addedBm += items.length;
        } else if (!have.has(b.u)) {
          have.add(b.u);
          bms.push(b);
          addedBm++;
        }
      }
      Store.set('bookmarks', bms);
    }
    if (res.history && res.history.length) {
      const hist = Store.get('history', []);
      const byUrl = new Map(hist.map((h) => [h.u, h]));
      for (const h of res.history) {
        const e = byUrl.get(h.u);
        if (e) { e.n = Math.max(e.n || 0, h.n || 0); if ((h.ts || 0) > (e.ts || 0)) e.ts = h.ts; continue; }
        byUrl.set(h.u, h);
        addedHist++;
      }
      const all = [...byUrl.values()].sort((a, b) => (b.ts || 0) - (a.ts || 0)).slice(0, 3000);
      Store.set('history', all);
    }
    return { bookmarks: addedBm, history: addedHist };
  }

  function mount(el, opts = {}) {
    if (!document.getElementById('imp-css')) {
      const st = document.createElement('style');
      st.id = 'imp-css';
      st.textContent = css;
      document.head.appendChild(st);
    }
    const what = { bookmarks: true, history: true, passwords: true };
    let sources = [], sel = null, busy = false, result = null, err = '';
    const draw = () => {
      if (!sources.length) {
        el.innerHTML = `<div class="imp"><div class="imp-empty">${sources.loading ? '<div class="imp-spin"></div>' : 'Не нашли других браузеров на этом компьютере. Пароли можно перенести из файла CSV — в разделе «Пароли».'}</div></div>`;
        return;
      }
      el.innerHTML = `<div class="imp">
        <div class="imp-list">${sources.map((s, i) => `<button class="imp-src${sel === s.id ? ' on' : ''}" data-i="${i}">
          <img alt="" src="${favService(s.icon, 120)}" onerror="this.style.visibility='hidden'"><div><div class="t">${escHtml(s.browser)}</div>${s.profile ? `<div class="s">${escHtml(s.profile)}</div>` : ''}</div></button>`).join('')}</div>
        ${sel ? `<div class="imp-what">${[['bookmarks', 'Закладки'], ['history', 'История'], ['passwords', 'Пароли']].map(([k, t]) =>
          `<div class="imp-chk${what[k] ? ' on' : ''}" data-k="${k}"><i>${CK}</i>${t}</div>`).join('')}</div>
        <div class="imp-go"><button class="imp-run" ${busy || !(what.bookmarks || what.history || what.passwords) ? 'disabled' : ''}>${busy ? 'Переносим…' : 'Перенести'}</button>
          ${busy ? '<div class="imp-spin"></div>' : '<span class="imp-hint">Если не получится — закройте тот браузер и повторите</span>'}</div>` : ''}
        ${err ? `<div class="imp-err">${escHtml(err)}</div>` : ''}
        ${result ? `<div class="imp-res"><div class="h">${CK}Данные перенесены</div>
          <div class="l">Закладки: ${result.bookmarks} · История: ${result.history} ${plural(result.history, 'страница', 'страницы', 'страниц')} · Пароли: ${result.passwords}</div></div>
          ${result.notes.map((n) => `<div class="imp-note">${escHtml(n)}</div>`).join('')}` : ''}
      </div>`;
      el.querySelectorAll('.imp-src').forEach((b) => b.addEventListener('click', () => {
        if (busy) return;
        sel = sources[+b.dataset.i].id; result = null; err = ''; draw();
      }));
      el.querySelectorAll('.imp-chk').forEach((c) => c.addEventListener('click', () => {
        if (busy) return;
        what[c.dataset.k] = !what[c.dataset.k]; draw();
      }));
      el.querySelector('.imp-run')?.addEventListener('click', run);
      opts.onDraw && opts.onDraw();
    };
    async function run() {
      if (busy || !sel) return;
      busy = true; err = ''; result = null; draw();
      try {
        const r = await window.__TAURI__.core.invoke('import_run', { id: sel, ...what });
        const m = merge(r);
        result = { bookmarks: m.bookmarks, history: m.history, passwords: r.passwords, notes: r.notes || [] };
        opts.onDone && opts.onDone(result);
      } catch (e) { err = String(e); }
      busy = false;
      draw();
    }
    sources = []; sources.loading = true; draw();
    window.__TAURI__.core.invoke('import_scan').then((list) => {
      sources = list || [];
      if (sources.length === 1) sel = sources[0].id;
      draw();
    }).catch(() => { sources = []; draw(); });
  }

  return { mount, merge };
})();
