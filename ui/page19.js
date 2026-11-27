cfg => {
  'use strict';
  if (window.__orbitPage19) return;
  const isTop = window.top === window;
  const ipc = window.ipc;
  const post = (type, value) => { try { ipc?.postMessage(JSON.stringify({ type, value })); } catch {} };
  const hostOf = h => String(h || '').toLowerCase().replace(/^www\./, '');
  let topHost = hostOf(location.hostname);
  try { const a = location.ancestorOrigins; if (a && a.length) topHost = hostOf(new URL(a[a.length - 1]).hostname); } catch {}
  const L = {
    pl: { pick: 'Kliknij element, który chcesz ukryć', parent: 'Większy obszar', cancel: 'Anuluj', hidden: 'Element ukryty', undo: 'Cofnij', translate: 'Przetłumacz', translating: 'Tłumaczenie…', copy: 'Kopiuj', copied: 'Skopiowano', failed: 'Nie udało się przetłumaczyć. Sprawdź połączenie.', ruler: 'Linijka · przeciągnij, aby zmierzyć', fonts: 'Czcionki · kliknij tekst, aby skopiować CSS', close: 'Zamknij (Esc)' },
    en: { pick: 'Click the element you want to hide', parent: 'Larger area', cancel: 'Cancel', hidden: 'Element hidden', undo: 'Undo', translate: 'Translate', translating: 'Translating…', copy: 'Copy', copied: 'Copied', failed: 'Couldn’t translate. Check your connection.', ruler: 'Ruler · drag to measure', fonts: 'Fonts · click text to copy CSS', close: 'Close (Esc)' },
    es: { pick: 'Haz clic en el elemento que quieres ocultar', parent: 'Área mayor', cancel: 'Cancelar', hidden: 'Elemento oculto', undo: 'Deshacer', translate: 'Traducir', translating: 'Traduciendo…', copy: 'Copiar', copied: 'Copiado', failed: 'No se pudo traducir. Comprueba la conexión.', ruler: 'Regla · arrastra para medir', fonts: 'Fuentes · haz clic en un texto para copiar CSS', close: 'Cerrar (Esc)' },
    ru: { pick: 'Нажмите на элемент, который нужно скрыть', parent: 'Больше', cancel: 'Отмена', hidden: 'Элемент скрыт', undo: 'Отменить', translate: 'Перевести', translating: 'Перевод…', copy: 'Копировать', copied: 'Скопировано', failed: 'Не удалось перевести. Проверьте подключение.', ruler: 'Линейка · перетащите, чтобы измерить', fonts: 'Шрифты · нажмите на текст, чтобы скопировать CSS', close: 'Закрыть (Esc)' },
    de: { pick: 'Klicken Sie auf das Element, das ausgeblendet werden soll', parent: 'Größerer Bereich', cancel: 'Abbrechen', hidden: 'Element ausgeblendet', undo: 'Rückgängig', translate: 'Übersetzen', translating: 'Wird übersetzt…', copy: 'Kopieren', copied: 'Kopiert', failed: 'Übersetzung fehlgeschlagen. Verbindung prüfen.', ruler: 'Lineal · zum Messen ziehen', fonts: 'Schriften · Text anklicken, um CSS zu kopieren', close: 'Schließen (Esc)' }
  };
  const T = L[cfg.lang] || L.en;
  const sheet = css => { const s = new CSSStyleSheet(); try { s.replaceSync(css); } catch {} return s; };
  const adopt = (s, on) => { try { const list = document.adoptedStyleSheets.filter(x => x !== s); document.adoptedStyleSheets = on ? [...list, s] : list; } catch {} };
  const svgNS = 'http://www.w3.org/2000/svg';
  const icon = (paths, size = 16) => { const s = document.createElementNS(svgNS, 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('width', size); s.setAttribute('height', size); for (const d of paths) { const p = document.createElementNS(svgNS, 'path'); p.setAttribute('d', d); s.append(p); } return s; };
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };

  /* ---------- shared overlay host (closed shadow DOM, CSP-safe) ---------- */
  const UI_CSS = `
  :host{all:initial}
  *{box-sizing:border-box;font-family:"Segoe UI",system-ui,sans-serif}
  svg{fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round;flex-shrink:0}
  .bar{position:fixed;left:50%;top:14px;transform:translateX(-50%);display:flex;align-items:center;gap:10px;padding:7px 8px 7px 14px;border-radius:999px;background:#151b26f2;color:#eef3fb;font-size:13px;box-shadow:0 10px 34px #0006,0 0 0 1px #ffffff1c;z-index:3;pointer-events:auto;white-space:nowrap}
  .bar button{border:0;border-radius:999px;padding:6px 12px;font-size:12px;cursor:pointer;background:#ffffff1a;color:#fff}
  .bar button:hover{background:#ffffff33}
  .bar .primary{background:#4f7cff}
  .box{position:fixed;pointer-events:none;border:2px solid #4f7cff;background:#4f7cff24;border-radius:3px;z-index:1;transition:all .06s}
  .tag{position:fixed;pointer-events:none;z-index:2;padding:3px 7px;border-radius:5px;background:#4f7cff;color:#fff;font:600 11px/1.4 Consolas,monospace;white-space:nowrap}
  .toast{position:fixed;left:50%;bottom:24px;transform:translateX(-50%);display:flex;align-items:center;gap:12px;padding:9px 10px 9px 16px;border-radius:12px;background:#151b26f2;color:#fff;font-size:13px;box-shadow:0 10px 30px #0005;pointer-events:auto;z-index:4}
  .toast button{border:0;border-radius:8px;padding:6px 11px;background:#4f7cff;color:#fff;font-size:12px;cursor:pointer}
  .shield{position:fixed;inset:0;z-index:0;pointer-events:auto;cursor:crosshair}
  .guide{position:fixed;pointer-events:none;background:#ff4f8b;z-index:1}
  .measure{position:fixed;pointer-events:none;border:1px dashed #ff4f8b;background:#ff4f8b1c;z-index:1}
  .pill{position:fixed;pointer-events:none;z-index:2;padding:3px 8px;border-radius:6px;background:#ff4f8b;color:#fff;font:600 11px/1.4 Consolas,monospace;white-space:nowrap}
  .font-card{position:fixed;pointer-events:none;z-index:2;min-width:220px;max-width:320px;padding:10px 12px;border-radius:12px;background:#151b26f5;color:#eef3fb;font-size:12px;box-shadow:0 12px 34px #0007}
  .font-card b{display:block;font-size:14px;font-weight:600;margin-bottom:6px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .font-card dl{display:grid;grid-template-columns:auto 1fr;gap:3px 12px;margin:0}
  .font-card dt{color:#9fb0c8}.font-card dd{margin:0;font-family:Consolas,monospace}
  .swatch{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px;vertical-align:-1px;box-shadow:0 0 0 1px #fff5}
  .tr-btn{position:fixed;z-index:5;display:flex;align-items:center;gap:6px;padding:6px 10px 6px 8px;border:0;border-radius:999px;background:#151b26f2;color:#fff;font-size:12px;cursor:pointer;box-shadow:0 6px 20px #0005,0 0 0 1px #ffffff1f;pointer-events:auto;animation:pop .14s ease-out}
  .tr-btn:hover{background:#26324a}
  .tr-card{position:fixed;z-index:5;width:min(380px,calc(100vw - 24px));padding:12px 14px 10px;border-radius:14px;background:#fff;color:#18202c;box-shadow:0 18px 48px #0003,0 0 0 1px #0000001a;pointer-events:auto;animation:pop .14s ease-out}
  .tr-card header{display:flex;align-items:center;gap:7px;font-size:11px;color:#667085;margin-bottom:6px}
  .tr-card header span{flex:1}
  .tr-card p{margin:0;font-size:14px;line-height:1.5;max-height:240px;overflow:auto;white-space:pre-wrap;user-select:text}
  .tr-card footer{display:flex;align-items:center;gap:8px;margin-top:10px}
  .tr-card footer small{flex:1;color:#98a2b3;font-size:11px}
  .tr-card button{border:0;border-radius:8px;padding:6px 10px;font-size:12px;cursor:pointer;background:#eef2f7;color:#18202c}
  .tr-card button:hover{background:#e2e8f0}
  .tr-card .x{padding:3px;background:none;color:#98a2b3}
  .tr-card .loading{color:#667085}
  .tr-card .error{color:#c2412d}
  @media (prefers-color-scheme:dark){.tr-card{background:#1d2430;color:#e8edf5;box-shadow:0 18px 48px #0008,0 0 0 1px #ffffff1a}.tr-card button{background:#2a3342;color:#e8edf5}.tr-card button:hover{background:#344055}}
  @keyframes pop{from{opacity:0;transform:translateY(4px) scale(.97)}}`;
  let uiHost, uiRoot;
  function ui() {
    if (!uiHost || !uiHost.isConnected) {
      uiHost = document.createElement('orbit-overlay');
      uiHost.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none;display:block';
      uiRoot = uiHost.attachShadow({ mode: 'closed' });
      uiRoot.adoptedStyleSheets = [sheet(UI_CSS)];
      (document.body || document.documentElement).append(uiHost);
    }
    return uiRoot;
  }
  const ours = n => n === uiHost;

  /* ---------- hidden elements ---------- */
  const hideSheet = new CSSStyleSheet();
  function setHidden(list) {
    const rules = [];
    for (const s of list || []) { try { document.querySelector(s); rules.push(`${s}{display:none!important}`); } catch {} }
    try { hideSheet.replaceSync(rules.join('\n')); } catch {}
    adopt(hideSheet, rules.length > 0);
  }
  let hiddenList = (cfg.hidden && cfg.hidden[topHost]) || [];
  setHidden(hiddenList);

  function selectorFor(node) {
    const parts = [];
    for (let n = node; n && n.nodeType === 1 && n !== document.documentElement && n !== document.body && parts.length < 7; n = n.parentElement) {
      let part = n.localName;
      if (n.id && /^[A-Za-z][\w-]{1,48}$/.test(n.id) && !/\d{4,}/.test(n.id)) { parts.unshift('#' + CSS.escape(n.id)); return parts.join(' > '); }
      const cls = [...n.classList].filter(c => /^[A-Za-z][\w-]{1,40}$/.test(c) && !/\d{3,}/.test(c) && !/^(active|hover|focus|open|show|shown|visible|selected|is-|js-)/.test(c)).slice(0, 2);
      if (cls.length) part += '.' + cls.map(c => CSS.escape(c)).join('.');
      const parent = n.parentElement;
      if (parent) {
        const same = [...parent.children].filter(c => c.localName === n.localName && (!cls.length || cls.every(k => c.classList.contains(k))));
        if (same.length > 1) part += `:nth-of-type(${[...parent.children].filter(c => c.localName === n.localName).indexOf(n) + 1})`;
      }
      parts.unshift(part);
      const sel = parts.join(' > ');
      try { if (document.querySelectorAll(sel).length === 1) return sel; } catch {}
    }
    return parts.join(' > ');
  }

  let picking = null;
  function picker() {
    if (!isTop || picking) return;
    stopDevkit();
    const root = ui();
    const box = el('div', 'box'), tag = el('div', 'tag');
    const bar = el('div', 'bar');
    const label = el('span', '', T.pick);
    const up = el('button', '', T.parent + ' ↑'), cancel = el('button', '', T.cancel);
    bar.append(icon(['M3 3l7 17 2.5-7.5L20 10z']), label, up, cancel);
    root.append(box, tag, bar);
    let current = null;
    const draw = () => {
      if (!current) { box.style.display = tag.style.display = 'none'; return; }
      const r = current.getBoundingClientRect();
      Object.assign(box.style, { display: 'block', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
      tag.textContent = `${current.localName}${current.id ? '#' + current.id : ''}${current.classList[0] ? '.' + current.classList[0] : ''}  ${Math.round(r.width)}×${Math.round(r.height)}`;
      Object.assign(tag.style, { display: 'block', left: Math.max(4, r.left) + 'px', top: (r.top > 26 ? r.top - 24 : r.bottom + 4) + 'px' });
    };
    const move = e => { const t = document.elementsFromPoint(e.clientX, e.clientY).find(n => !ours(n) && n !== document.documentElement && n !== document.body); if (t && t !== current) { current = t; draw(); } };
    const block = e => { if (e.composedPath().includes(uiHost)) return; e.preventDefault(); e.stopImmediatePropagation(); };
    const click = e => {
      if (e.composedPath().includes(uiHost)) return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (!current) return;
      const sel = selectorFor(current);
      stop();
      if (!sel) return;
      hiddenList = [...hiddenList.filter(s => s !== sel), sel];
      setHidden(hiddenList);
      post('page19-hide', sel);
      toast(T.hidden, T.undo, () => { hiddenList = hiddenList.filter(s => s !== sel); setHidden(hiddenList); post('page19-unhide', sel); });
    };
    const key = e => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); stop(); }
      else if (e.key === 'ArrowUp' && current?.parentElement && current.parentElement !== document.body) { e.preventDefault(); current = current.parentElement; draw(); }
    };
    up.onclick = () => { if (current?.parentElement && current.parentElement !== document.body) { current = current.parentElement; draw(); } };
    cancel.onclick = () => stop();
    const scroll = () => draw();
    const opts = { capture: true };
    addEventListener('pointermove', move, opts); addEventListener('click', click, opts); addEventListener('keydown', key, opts);
    for (const t of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'auxclick', 'contextmenu']) addEventListener(t, block, opts);
    addEventListener('scroll', scroll, opts);
    document.documentElement.style.setProperty('cursor', 'crosshair', 'important');
    function stop() {
      removeEventListener('pointermove', move, opts); removeEventListener('click', click, opts); removeEventListener('keydown', key, opts); removeEventListener('scroll', scroll, opts);
      for (const t of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'auxclick', 'contextmenu']) removeEventListener(t, block, opts);
      document.documentElement.style.removeProperty('cursor');
      box.remove(); tag.remove(); bar.remove(); picking = null;
    }
    picking = stop;
  }

  let toastTimer = 0, toastNode = null;
  function toast(text, actionText, action) {
    const root = ui();
    toastNode?.remove(); clearTimeout(toastTimer);
    const t = el('div', 'toast'); t.append(el('span', '', text));
    if (actionText) { const b = el('button', '', actionText); b.onclick = () => { action(); t.remove(); }; t.append(b); }
    root.append(t); toastNode = t;
    toastTimer = setTimeout(() => t.remove(), 5000);
  }

  /* ---------- dark pages: recolour instead of inverting ---------- */
  const dark = (() => {
    const base = sheet('html{color-scheme:dark!important;background-color:rgb(24, 26, 30)!important}img,video,picture{filter:brightness(.9)}::placeholder{color:rgb(135, 142, 153)!important}::selection{background:rgb(52, 84, 140)!important;color:#fff!important}');
    const rules = new CSSStyleSheet();
    const made = new Map(), outputs = new Set();
    let on = false, observer = null, queue = [], queued = new WeakSet(), scheduled = false, nextKey = 0;
    const parse = c => { const m = /^rgba?\((\d+(?:\.\d+)?), (\d+(?:\.\d+)?), (\d+(?:\.\d+)?)(?:, ([\d.]+))?\)$/.exec(c || ''); return m ? [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]] : null; };
    const toHsl = (r, g, b) => { r /= 255; g /= 255; b /= 255; const max = Math.max(r, g, b), min = Math.min(r, g, b), l = (max + min) / 2; let h = 0, s = 0; if (max !== min) { const d = max - min; s = l > .5 ? d / (2 - max - min) : d / (max + min); h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4; h /= 6; } return [h, s, l]; };
    const toRgb = (h, s, l) => { if (!s) { const v = Math.round(l * 255); return [v, v, v]; } const q = l < .5 ? l * (1 + s) : l + s - l * s, p = 2 * l - q; const f = t => { t = (t + 1) % 1; return t < 1 / 6 ? p + (q - p) * 6 * t : t < .5 ? q : t < 2 / 3 ? p + (q - p) * (2 / 3 - t) * 6 : p; }; return [f(h + 1 / 3), f(h), f(h - 1 / 3)].map(v => Math.round(v * 255)); };
    const lum = (r, g, b) => (.2126 * r + .7152 * g + .0722 * b) / 255;
    const fmt = ([r, g, b], a) => a >= 1 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${Math.round(a * 1000) / 1000})`;
    function map(kind, value) {
      const c = parse(value);
      if (!c || c[3] === 0 || outputs.has(value)) return null;
      const [r, g, b, a] = c, [h, s, l] = toHsl(r, g, b), y = lum(r, g, b);
      let out;
      if (kind === 'bg') { if (y < .42) return null; out = toRgb(h, s * .7, .095 + (1 - l) * .2); }
      else if (kind === 'fg') { if (y > .56) return null; out = toRgb(h, Math.min(s, .85), Math.max(.66, .9 - l * .38)); }
      else { if (y < .3) return null; out = toRgb(h, s * .6, .2 + (1 - l) * .18); }
      const v = fmt(out, a); outputs.add(v); return v;
    }
    function rule(kind, value) {
      const id = kind + value;
      if (made.has(id)) return made.get(id);
      const mapped = map(kind, value);
      if (!mapped) { made.set(id, null); return null; }
      const key = (nextKey++).toString(36);
      const prop = kind === 'bg' ? 'background-color' : kind === 'fg' ? 'color' : 'border-color';
      try { rules.insertRule(`[data-orbit-d${kind}="${key}"]{${prop}:${mapped}!important}`, rules.cssRules.length); } catch {}
      if (kind === 'fg') try { rules.insertRule(`svg[data-orbit-dfg="${key}"]:not([fill]),[data-orbit-dfg="${key}"] svg:not([fill]){fill:currentColor}`, rules.cssRules.length); } catch {}
      made.set(id, key); return key;
    }
    function paint(n) {
      if (n.nodeType !== 1 || ours(n)) return;
      const cs = getComputedStyle(n);
      const bg = rule('bg', cs.backgroundColor); if (bg) n.setAttribute('data-orbit-dbg', bg);
      const fg = rule('fg', cs.color); if (fg) n.setAttribute('data-orbit-dfg', fg);
      if (cs.borderTopStyle !== 'none' || cs.borderBottomStyle !== 'none' || cs.borderLeftStyle !== 'none') { const bd = rule('bd', cs.borderTopColor); if (bd) n.setAttribute('data-orbit-dbd', bd); }
      if (n.namespaceURI === svgNS && n.localName !== 'svg') { const f = parse(cs.fill); if (f && f[3] && lum(f[0], f[1], f[2]) < .35 && toHsl(f[0], f[1], f[2])[1] < .25) n.style.setProperty('fill', 'rgb(214, 219, 227)', 'important'); }
    }
    function enqueue(n) { if (n && n.nodeType === 1 && !queued.has(n)) { queued.add(n); queue.push(n); } }
    function run(deadline) {
      scheduled = false;
      const end = performance.now() + (deadline === true ? 60 : 12);
      while (queue.length && on) {
        const n = queue.shift(); queued.delete(n);
        paint(n);
        if (performance.now() > end) break;
      }
      if (queue.length && on) schedule();
    }
    function schedule() { if (!scheduled) { scheduled = true; requestAnimationFrame(() => run()); } }
    function scan(root) { enqueue(root); const all = root.querySelectorAll ? root.querySelectorAll('*') : []; for (let i = 0; i < all.length && i < 40000; i++) enqueue(all[i]); schedule(); }
    function start() {
      adopt(base, true); adopt(rules, true);
      if (document.documentElement) scan(document.documentElement);
      observer = new MutationObserver(list => {
        for (const m of list) {
          if (m.type === 'childList') { for (const n of m.addedNodes) if (n.nodeType === 1) scan(n); }
          else if (m.target.nodeType === 1) { enqueue(m.target); const kids = m.target.querySelectorAll('*'); for (let i = 0; i < kids.length && i < 400; i++) enqueue(kids[i]); }
        }
        schedule();
      });
      observer.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style'] });
      if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => { if (on) { scan(document.documentElement); run(true); } }, { once: true });
      addEventListener('load', () => { if (on) scan(document.documentElement); }, { once: true });
    }
    return {
      set(value) {
        value = Boolean(value);
        if (value === on) return;
        on = value;
        if (on) start();
        else { observer?.disconnect(); observer = null; queue = []; queued = new WeakSet(); adopt(base, false); adopt(rules, false); }
      },
      get on() { return on; }
    };
  })();
  if ((cfg.dark || []).includes(topHost)) dark.set(true);

  /* ---------- translate a selection ---------- */
  let translateOn = Boolean(cfg.translate), trButton = null, trCard = null, trSeq = 0, trText = '';
  const editable = n => { const e = n?.nodeType === 1 ? n : n?.parentElement; return Boolean(e?.closest?.('input,textarea,[contenteditable=""],[contenteditable=true]')); };
  function closeTranslate() { trButton?.remove(); trButton = null; trCard?.remove(); trCard = null; }
  function place(node, rect, width, height) {
    const x = Math.min(Math.max(8, rect.right - width), innerWidth - width - 8);
    const below = rect.bottom + 8 + height < innerHeight;
    node.style.left = x + 'px';
    node.style.top = (below ? rect.bottom + 8 : Math.max(8, rect.top - height - 8)) + 'px';
  }
  function showButton(rect, text) {
    closeTranslate();
    const b = el('button', 'tr-btn');
    b.append(icon(['M4 5h8', 'M8 3v2', 'M10 5c-1 4-3 7-6 9', 'M6 9c1 2 3 4 5 5', 'M13 20l4-9 4 9', 'M14.5 17h5'], 15), el('span', '', T.translate));
    b.addEventListener('pointerdown', e => e.preventDefault());
    b.addEventListener('click', () => openCard(rect, text));
    ui().append(b); trButton = b; place(b, rect, 120, 32);
  }
  function openCard(rect, text) {
    closeTranslate();
    const id = ++trSeq; trText = text;
    const card = el('div', 'tr-card');
    const head = el('header'); head.append(icon(['M4 5h8', 'M8 3v2', 'M10 5c-1 4-3 7-6 9', 'M6 9c1 2 3 4 5 5', 'M13 20l4-9 4 9', 'M14.5 17h5'], 14));
    const langs = el('span', '', T.translating); const x = el('button', 'x'); x.append(icon(['M6 6l12 12', 'M18 6L6 18'], 14)); x.title = T.close; x.onclick = closeTranslate;
    head.append(langs, x);
    const body = el('p', 'loading', T.translating);
    const foot = el('footer'); const copy = el('button', '', T.copy); copy.disabled = true;
    foot.append(el('small', '', 'Google Translate'), copy);
    card.append(head, body, foot);
    card.addEventListener('pointerdown', e => e.stopPropagation());
    ui().append(card); trCard = card; place(card, rect, Math.min(380, innerWidth - 24), 150);
    card._orbit = { id, langs, body, copy };
    post('page19-translate', { id, text });
  }
  function translated(id, result) {
    const c = trCard?._orbit;
    if (!c || c.id !== id) return;
    c.body.className = result?.ok ? '' : 'error';
    c.body.textContent = result?.ok ? result.text : T.failed;
    if (result?.ok) {
      let names = '';
      try { const dn = new Intl.DisplayNames([cfg.lang], { type: 'language' }); names = `${result.from ? dn.of(result.from) : '?'} → ${dn.of(result.to)}`; } catch { names = `${result.from} → ${result.to}`; }
      c.langs.textContent = names;
      c.copy.disabled = false;
      c.copy.onclick = () => navigator.clipboard?.writeText(result.text).then(() => { c.copy.textContent = T.copied; }).catch(() => {});
    } else c.langs.textContent = '';
  }
  if (isTop) {
    addEventListener('mouseup', e => {
      if (!translateOn || e.button !== 0 || picking || devkitStop || e.composedPath().includes(uiHost)) return;
      setTimeout(() => {
        const sel = getSelection(), text = sel?.toString().trim() || '';
        if (!text || text.length < 2 || text.length > 1800 || !sel.rangeCount || editable(sel.anchorNode)) { if (!trCard) closeTranslate(); return; }
        const r = sel.getRangeAt(0).getBoundingClientRect();
        if (!r.width && !r.height) return;
        showButton(r, text);
      }, 10);
    }, true);
    addEventListener('pointerdown', e => { if (!e.composedPath().includes(uiHost)) closeTranslate(); }, true);
    addEventListener('keydown', e => { if (e.key === 'Escape' && (trButton || trCard)) closeTranslate(); }, true);
    addEventListener('scroll', () => { trButton?.remove(); trButton = null; }, { capture: true, passive: true });
  }

  /* ---------- creator tools: ruler and fonts ---------- */
  let devkitStop = null;
  function stopDevkit() { devkitStop?.(); }
  const hex = c => { const p = /rgba?\((\d+), (\d+), (\d+)/.exec(c || ''); return p ? '#' + [p[1], p[2], p[3]].map(v => (+v).toString(16).padStart(2, '0')).join('') : c; };
  function devkit(mode) {
    if (!isTop) return;
    stopDevkit(); picking?.();
    closeTranslate();
    const root = ui(), nodes = [];
    const add = n => { root.append(n); nodes.push(n); return n; };
    const bar = add(el('div', 'bar'));
    const close = el('button', '', T.close);
    bar.append(icon(mode === 'ruler' ? ['M3 17l14-14 4 4L7 21z', 'M7 13l2 2', 'M10 10l2 2', 'M13 7l2 2'] : ['M4 20l6-16 6 16', 'M6.5 14h7', 'M17 20h4']), el('span', '', mode === 'ruler' ? T.ruler : T.fonts), close);
    const opts = { capture: true };
    const listeners = [];
    const on = (t, f, o = opts) => { addEventListener(t, f, o); listeners.push([t, f, o]); };
    const key = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); stop(); } };
    on('keydown', key);
    close.onclick = () => stop();
    if (mode === 'ruler') {
      const shield = add(el('div', 'shield'));
      const gx = add(el('div', 'guide')), gy = add(el('div', 'guide')), box = add(el('div', 'box')), rect = add(el('div', 'measure')), pill = add(el('div', 'pill'));
      gx.style.cssText = 'left:0;right:0;height:1px'; gy.style.cssText = 'top:0;bottom:0;width:1px';
      rect.style.display = 'none';
      let start = null;
      shield.addEventListener('pointermove', e => {
        gx.style.top = e.clientY + 'px'; gy.style.left = e.clientX + 'px';
        if (start) {
          const x = Math.min(start.x, e.clientX), y = Math.min(start.y, e.clientY), w = Math.abs(e.clientX - start.x), h = Math.abs(e.clientY - start.y);
          Object.assign(rect.style, { display: 'block', left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
          pill.textContent = `${w} × ${h} px · ${Math.round(Math.hypot(w, h))} px`;
          box.style.display = 'none';
        } else {
          const t = document.elementsFromPoint(e.clientX, e.clientY).find(n => !ours(n) && n !== document.documentElement);
          if (t) { const r = t.getBoundingClientRect(); Object.assign(box.style, { display: 'block', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' }); pill.textContent = `${t.localName} · ${Math.round(r.width)} × ${Math.round(r.height)} px  (x ${Math.round(e.clientX)}, y ${Math.round(e.clientY)})`; }
        }
        pill.style.left = Math.min(e.clientX + 14, innerWidth - 260) + 'px'; pill.style.top = Math.min(e.clientY + 16, innerHeight - 30) + 'px';
      });
      shield.addEventListener('pointerdown', e => { start = { x: e.clientX, y: e.clientY }; shield.setPointerCapture(e.pointerId); });
      shield.addEventListener('pointerup', () => { start = null; });
      shield.addEventListener('wheel', e => { shield.style.pointerEvents = 'none'; setTimeout(() => { shield.style.pointerEvents = ''; }, 120); }, { passive: true });
    } else {
      const box = add(el('div', 'box')), card = add(el('div', 'font-card'));
      card.style.display = 'none';
      const row = (dl, k, v, color) => { const dt = el('dt', '', k), dd = el('dd'); if (color) { const s = el('span', 'swatch'); s.style.background = color; dd.append(s); } dd.append(document.createTextNode(v)); dl.append(dt, dd); };
      let current = null, css = '';
      on('pointermove', e => {
        if (e.composedPath().includes(uiHost)) return;
        const t = e.target; if (!t || t.nodeType !== 1 || t === current) return;
        current = t;
        const cs = getComputedStyle(t), r = t.getBoundingClientRect();
        Object.assign(box.style, { display: 'block', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
        const family = cs.fontFamily.split(',')[0].replace(/["']/g, '').trim();
        card.replaceChildren(); card.append(el('b', '', family));
        const dl = el('dl');
        row(dl, 'size', `${cs.fontSize} / ${cs.lineHeight}`); row(dl, 'weight', cs.fontWeight + (cs.fontStyle !== 'normal' ? ' ' + cs.fontStyle : ''));
        row(dl, 'color', hex(cs.color), cs.color);
        if (cs.letterSpacing !== 'normal') row(dl, 'spacing', cs.letterSpacing);
        row(dl, 'stack', cs.fontFamily.length > 60 ? cs.fontFamily.slice(0, 57) + '…' : cs.fontFamily);
        card.append(dl); card.style.display = 'block';
        css = `font-family: ${cs.fontFamily};\nfont-size: ${cs.fontSize};\nfont-weight: ${cs.fontWeight};\nline-height: ${cs.lineHeight};\ncolor: ${hex(cs.color)};`;
        const cx = r.left, cy = r.bottom + 8 + 150 < innerHeight ? r.bottom + 8 : Math.max(8, r.top - 158);
        card.style.left = Math.min(Math.max(8, cx), innerWidth - 330) + 'px'; card.style.top = cy + 'px';
      });
      on('click', e => { if (e.composedPath().includes(uiHost)) return; e.preventDefault(); e.stopImmediatePropagation(); if (css) navigator.clipboard?.writeText(css).then(() => toast(T.copied)).catch(() => {}); });
    }
    function stop() { for (const [t, f, o] of listeners) removeEventListener(t, f, o); for (const n of nodes) n.remove(); devkitStop = null; }
    devkitStop = stop;
  }

  /* ---------- media session hook (Spotify, YouTube Music, SoundCloud…) ---------- */
  const handlers = {};
  const tracked = new Set();
  if (isTop) {
    try {
      const ms = navigator.mediaSession;
      if (ms && ms.setActionHandler) {
        const original = ms.setActionHandler.bind(ms);
        Object.defineProperty(ms, 'setActionHandler', { configurable: true, value: (action, fn) => { handlers[action] = fn || null; return original(action, fn); } });
      }
    } catch {}
    try {
      const play = HTMLMediaElement.prototype.play;
      Object.defineProperty(HTMLMediaElement.prototype, 'play', { configurable: true, writable: true, value: function () { tracked.add(new WeakRef(this)); if (tracked.size > 40) { for (const r of tracked) if (!r.deref()) tracked.delete(r); } return play.apply(this, arguments); } });
    } catch {}
  }
  const elements = () => { const all = new Set(document.querySelectorAll('video,audio')); for (const r of tracked) { const m = r.deref(); if (m) all.add(m); else tracked.delete(r); } return [...all]; };
  function mediaToggle(pause) {
    const action = pause ? 'pause' : 'play';
    if (handlers[action]) { try { handlers[action]({ action }); return true; } catch {} }
    const list = elements();
    if (pause) list.forEach(m => { try { m.pause(); } catch {} });
    else (list.find(m => m.paused && m.currentTime > 0) || list[0])?.play()?.catch(() => {});
    return list.length > 0;
  }
  function mediaSkip(next) {
    const action = next ? 'nexttrack' : 'previoustrack';
    if (handlers[action]) { try { handlers[action]({ action }); return true; } catch {} }
    const m = elements().find(m => !m.paused) || elements()[0];
    if (m && isFinite(m.duration)) m.currentTime = Math.max(0, Math.min(m.duration, m.currentTime + (next ? 10 : -10)));
    return Boolean(m);
  }
  function media() {
    const md = navigator.mediaSession?.metadata;
    const art = md?.artwork?.length ? [...md.artwork].sort((a, b) => parseInt(b.sizes) - parseInt(a.sizes)).find(a => a.src)?.src : '';
    return { title: md?.title || '', artist: md?.artist || '', album: md?.album || '', artwork: /^https:\/\//.test(art || '') ? art : '', state: navigator.mediaSession?.playbackState || 'none', next: Boolean(handlers.nexttrack), prev: Boolean(handlers.previoustrack) };
  }

  Object.defineProperty(window, '__orbitPage19', {
    value: Object.freeze({
      dark: v => dark.set(v),
      hidden: list => { hiddenList = Array.isArray(list) ? list : []; setHidden(hiddenList); },
      picker,
      devkit,
      translated,
      setTranslate: v => { translateOn = Boolean(v); if (!translateOn) closeTranslate(); },
      mediaToggle, mediaSkip, media
    })
  });
}
