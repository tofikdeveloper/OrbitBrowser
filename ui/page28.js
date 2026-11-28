cfg => {
  'use strict';
  // Orbit 0.27 page script: per-tab volume, the highlighter and the privacy
  // signals behind the A–F grade. Nothing here changes how a page works.
  if (window.__orbitPage28) return;
  window.__orbitPage28 = true;
  const isTop = window.top === window;
  const ipc = window.ipc;
  const post = (type, value) => { try { ipc?.postMessage(JSON.stringify({ type, value })); } catch {} };
  const safe = fn => (...a) => { try { return fn(...a); } catch { return undefined; } };

  /* ---------------- volume ---------------- */
  const vol = { f: 1 };
  const wanted = new WeakMap();
  const media = new Set();
  const gains = new Set();
  const proto = window.HTMLMediaElement?.prototype;
  const desc = proto && Object.getOwnPropertyDescriptor(proto, 'volume');
  if (desc?.get && desc?.set) {
    Object.defineProperty(proto, 'volume', {
      configurable: true, enumerable: desc.enumerable,
      get() { return wanted.has(this) ? wanted.get(this) : desc.get.call(this); },
      set(v) {
        const n = Number(v);
        if (!(n >= 0 && n <= 1)) return desc.set.call(this, v);
        wanted.set(this, n); media.add(new WeakRef(this));
        desc.set.call(this, n * vol.f);
      }
    });
    const play = proto.play;
    proto.play = function (...a) { safe(track)(this); return play.apply(this, a); };
  }
  function track(el) {
    if (!wanted.has(el)) { wanted.set(el, desc.get.call(el)); media.add(new WeakRef(el)); }
    desc.set.call(el, wanted.get(el) * vol.f);
  }
  const AN = window.AudioNode?.prototype, ADN = window.AudioDestinationNode;
  if (AN && ADN) {
    const connect = AN.connect, disconnect = AN.disconnect, nodes = new WeakMap();
    const gainFor = dest => {
      const ctx = dest.context;
      if (window.OfflineAudioContext && ctx instanceof OfflineAudioContext) return null;
      let g = nodes.get(ctx);
      if (!g) { g = ctx.createGain(); g.gain.value = vol.f; connect.call(g, dest); nodes.set(ctx, g); gains.add(new WeakRef(g)); }
      return g;
    };
    AN.connect = function (dest, ...rest) {
      const g = dest instanceof ADN && safe(gainFor)(dest);
      if (g) { connect.call(this, g, ...rest); return dest; }
      return connect.call(this, dest, ...rest);
    };
    AN.disconnect = function (dest, ...rest) {
      const g = dest instanceof ADN && safe(gainFor)(dest);
      return g ? disconnect.call(this, g, ...rest) : disconnect.call(this, ...(dest === undefined ? [] : [dest, ...rest]));
    };
  }
  const applyVolume = safe(f => {
    vol.f = Math.max(0, Math.min(1, Number(f) || 0));
    document.querySelectorAll('video,audio').forEach(el => safe(track)(el));
    for (const ref of media) { const el = ref.deref(); if (el) safe(track)(el); else media.delete(ref); }
    for (const ref of gains) { const g = ref.deref(); if (g) g.gain.value = vol.f; else gains.delete(ref); }
    for (let i = 0; i < window.frames.length; i++) { try { window.frames[i].postMessage({ __orbitVol28: vol.f }, '*'); } catch {} }
  });
  addEventListener('message', e => {
    const d = e.data;
    if (!d || typeof d !== 'object') return;
    if (typeof d.__orbitVol28 === 'number' && e.source === window.parent && !isTop) applyVolume(d.__orbitVol28);
    else if (d.__orbitVolAsk28 === 1 && e.source && e.source !== window && vol.f !== 1) { try { e.source.postMessage({ __orbitVol28: vol.f }, '*'); } catch {} }
  });
  if (isTop) window.__orbitVolume28 = applyVolume;
  if (cfg.test) window.__orbitVol28Debug = () => vol.f;
  else { try { window.parent.postMessage({ __orbitVolAsk28: 1 }, '*'); } catch {} }

  if (!isTop || !/^https?:$/.test(location.protocol)) return;

  /* ---------------- privacy signals ---------------- */
  const fp = new Set(), texted = new WeakSet();
  const hook = (obj, name, wrap) => { const orig = obj?.[name]; if (typeof orig === 'function') obj[name] = wrap(orig); };
  const C2D = window.CanvasRenderingContext2D?.prototype;
  hook(C2D, 'fillText', o => function (...a) { safe(() => texted.add(this.canvas))(); return o.apply(this, a); });
  hook(C2D, 'strokeText', o => function (...a) { safe(() => texted.add(this.canvas))(); return o.apply(this, a); });
  hook(C2D, 'getImageData', o => function (...a) { if (texted.has(this.canvas)) note('canvas'); return o.apply(this, a); });
  hook(window.HTMLCanvasElement?.prototype, 'toDataURL', o => function (...a) { if (texted.has(this)) note('canvas'); return o.apply(this, a); });
  hook(window.HTMLCanvasElement?.prototype, 'toBlob', o => function (...a) { if (texted.has(this)) note('canvas'); return o.apply(this, a); });
  for (const GL of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) hook(GL?.prototype, 'getParameter', o => function (p, ...a) { if (p === 37445 || p === 37446) note('webgl'); return o.call(this, p, ...a); });
  hook(window.OfflineAudioContext?.prototype, 'startRendering', o => function (...a) { note('audio'); return o.apply(this, a); });
  const SLD = ['co', 'com', 'org', 'net', 'gov', 'ac', 'edu', 'or', 'ne', 'go'];
  const site = host => { const p = host.replace(/\.$/, '').split('.'); if (p.length <= 2 || /^[\d.]+$/.test(host)) return host; return p.slice(SLD.includes(p[p.length - 2]) && p[p.length - 1].length === 2 ? -3 : -2).join('.'); };
  const home = site(location.hostname);
  let sent = '', timer = 0, last = 0;
  function report() {
    timer = 0; last = Date.now();
    const third = new Set();
    for (const e of performance.getEntriesByType('resource')) { try { const h = new URL(e.name).hostname; if (h && site(h) !== home) third.add(site(h)); } catch {} }
    const value = { third: third.size, fp: [...fp] };
    const key = JSON.stringify(value);
    if (key !== sent) { sent = key; post('page28-privacy', value); }
  }
  function note(kind) { if (!fp.has(kind)) { fp.add(kind); schedule(); } }
  function schedule() { if (!timer) timer = setTimeout(safe(report), Math.max(800, 4000 - (Date.now() - last))); }
  safe(() => new PerformanceObserver(() => schedule()).observe({ type: 'resource', buffered: true }))();
  addEventListener('load', () => setTimeout(safe(report), 1200), { once: true });

  /* ---------------- highlighter ---------------- */
  const L = {
    pl: { mark: 'Zakreśl', remove: 'Usuń', colors: ['Żółty', 'Zielony', 'Niebieski', 'Różowy'] },
    en: { mark: 'Highlight', remove: 'Remove', colors: ['Yellow', 'Green', 'Blue', 'Pink'] },
    es: { mark: 'Resaltar', remove: 'Quitar', colors: ['Amarillo', 'Verde', 'Azul', 'Rosa'] },
    ru: { mark: 'Выделить', remove: 'Убрать', colors: ['Жёлтый', 'Зелёный', 'Синий', 'Розовый'] },
    de: { mark: 'Markieren', remove: 'Entfernen', colors: ['Gelb', 'Grün', 'Blau', 'Rosa'] },
  };
  const T = L[cfg.lang] || L.en;
  const COLORS = { yellow: ['rgba(255,214,10,.42)', '#ffd60a'], green: ['rgba(52,199,89,.32)', '#34c759'], blue: ['rgba(10,132,255,.26)', '#0a84ff'], pink: ['rgba(255,55,95,.26)', '#ff375f'] };
  const NAMES = Object.keys(COLORS);
  const saved = new Map(), shown = new Set();
  const SKIP = /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|INPUT|SELECT|OPTION|TEMPLATE)$/;

  const paint = (m, color) => { m.style.background = COLORS[color]?.[0] || COLORS.yellow[0]; m.style.color = 'inherit'; m.style.borderRadius = '3px'; m.style.boxDecorationBreak = 'clone'; m.style.webkitBoxDecorationBreak = 'clone'; m.style.cursor = 'pointer'; m.style.padding = '0 1px'; };
  function wrap(range, id, color) {
    const root = range.commonAncestorContainer.nodeType === 3 ? range.commonAncestorContainer.parentNode : range.commonAncestorContainer;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const nodes = [];
    for (let n = walker.currentNode.nodeType === 3 ? walker.currentNode : walker.nextNode(); n; n = walker.nextNode()) {
      if (range.intersectsNode(n) && n.data.length && !SKIP.test(n.parentNode?.nodeName || '') && !n.parentNode?.closest?.('orbit-hl-ui')) nodes.push(n);
    }
    let made = 0;
    for (let n of nodes) {
      const start = n === range.startContainer ? range.startOffset : 0;
      const end = n === range.endContainer ? range.endOffset : n.data.length;
      if (start >= end) continue;
      if (end < n.data.length) n.splitText(end);
      if (start > 0) n = n.splitText(start);
      if (!n.data.trim()) continue;
      const m = document.createElement('orbit-mark');
      m.dataset.orbitId = id; m.dataset.orbitColor = color; paint(m, color);
      n.parentNode.insertBefore(m, n); m.appendChild(n); made++;
    }
    return made;
  }
  const marks = id => [...document.querySelectorAll('orbit-mark')].filter(m => m.dataset.orbitId === id);
  function unwrap(id) {
    for (const m of marks(id)) { const p = m.parentNode; while (m.firstChild) p.insertBefore(m.firstChild, m); m.remove(); p.normalize(); }
    shown.delete(id);
  }
  const bodyText = () => document.body ? document.body.textContent : '';
  function rangeAt(start, end) {
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    let pos = 0, r = document.createRange(), began = false;
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const len = n.data.length;
      if (!began && start < pos + len) { r.setStart(n, start - pos); began = true; }
      if (began && end <= pos + len) { r.setEnd(n, end - pos); return r; }
      pos += len;
    }
    return null;
  }
  function restore(h) {
    if (shown.has(h.id) || marks(h.id).length) { shown.add(h.id); return true; }
    const full = bodyText();
    let best = -1, bestScore = -1;
    for (let i = full.indexOf(h.text), k = 0; i >= 0 && k < 200; i = full.indexOf(h.text, i + 1), k++) {
      let s = 0;
      const pre = h.prefix || '', suf = h.suffix || '';
      while (s < pre.length && full[i - 1 - s] === pre[pre.length - 1 - s]) s++;
      let t = 0;
      while (t < suf.length && full[i + h.text.length + t] === suf[t]) t++;
      if (s + t > bestScore) { bestScore = s + t; best = i; }
    }
    if (best < 0) return false;
    const r = rangeAt(best, best + h.text.length);
    if (r && wrap(r, h.id, h.color)) { shown.add(h.id); return true; }
    return false;
  }
  const restoreAll = safe(() => { for (const h of saved.values()) safe(restore)(h); });
  let watch = null;
  window.__orbit28 = {
    init: safe(data => {
      for (const h of data?.highlights || []) saved.set(h.id, h);
      if (!saved.size) return;
      const run = () => { restoreAll(); setTimeout(restoreAll, 1800); };
      if (document.readyState === 'loading') addEventListener('DOMContentLoaded', run, { once: true }); else run();
      // pages that build their text later
      let n = 0;
      watch = new MutationObserver(() => { if (++n > 40 || [...saved.keys()].every(id => shown.has(id))) { watch.disconnect(); return; } clearTimeout(watch.t); watch.t = setTimeout(restoreAll, 400); });
      const start = () => document.body && watch.observe(document.body, { childList: true, subtree: true });
      if (document.body) start(); else addEventListener('DOMContentLoaded', start, { once: true });
      setTimeout(() => watch?.disconnect(), 15000);
    }),
    remove: safe(id => { saved.delete(id); unwrap(id); hide(); }),
  };

  // the floating bar, in a closed shadow root so pages cannot style or read it
  let host = null, bar = null, current = null;
  function ui() {
    if (host) return;
    host = document.createElement('orbit-hl-ui');
    host.style.position = 'fixed'; host.style.zIndex = '2147483647'; host.style.left = '0'; host.style.top = '0'; host.style.display = 'none';
    const root = host.attachShadow({ mode: 'closed' });
    const css = `.bar{display:flex;align-items:center;gap:6px;padding:6px 8px 6px 6px;border-radius:999px;background:rgba(28,30,38,.86);backdrop-filter:blur(18px) saturate(1.8);-webkit-backdrop-filter:blur(18px) saturate(1.8);box-shadow:0 10px 30px rgba(0,0,0,.28),inset 0 1px 0 rgba(255,255,255,.16);font:600 12.5px/1 system-ui,'Segoe UI',sans-serif;color:#fff;animation:in .16s cubic-bezier(.2,.9,.3,1.3)}
@keyframes in{from{opacity:0;transform:translateY(6px) scale(.92)}to{opacity:1;transform:none}}
button{all:unset;cursor:pointer}.dot{width:18px;height:18px;border-radius:50%;box-shadow:inset 0 0 0 2px rgba(255,255,255,.35);transition:transform .12s}.dot:hover,.dot:focus-visible{transform:scale(1.18)}.dot.on{box-shadow:inset 0 0 0 2px #fff,0 0 0 2px rgba(255,255,255,.25)}
.act{padding:5px 9px;border-radius:999px;background:rgba(255,255,255,.12)}.act:hover,.act:focus-visible{background:rgba(255,255,255,.22)}`;
    try { const sheet = new CSSStyleSheet(); sheet.replaceSync(css); root.adoptedStyleSheets = [sheet]; } catch { const s = document.createElement('style'); s.textContent = css; root.append(s); }
    bar = document.createElement('div'); bar.className = 'bar'; bar.setAttribute('role', 'toolbar');
    root.append(bar);
    host.addEventListener('mousedown', e => e.preventDefault());
    (document.body || document.documentElement).append(host);
  }
  function hide() { if (host) host.style.display = 'none'; current = null; }
  function show(rect, existing) {
    ui();
    bar.replaceChildren();
    NAMES.forEach((name, i) => {
      const b = document.createElement('button'); b.className = 'dot' + (existing && existing.color === name ? ' on' : '');
      b.style.background = COLORS[name][1]; b.title = T.colors[i]; b.setAttribute('aria-label', (existing ? '' : T.mark + ': ') + T.colors[i]);
      b.addEventListener('click', safe(() => existing ? recolor(existing, name) : add(name)));
      bar.append(b);
    });
    const act = document.createElement('button'); act.className = 'act';
    act.textContent = existing ? T.remove : T.mark;
    act.addEventListener('click', safe(() => existing ? removeMark(existing) : add('yellow')));
    bar.append(act);
    host.style.display = 'block';
    const w = bar.offsetWidth || 180, h = bar.offsetHeight || 32;
    const x = Math.max(8, Math.min(innerWidth - w - 8, rect.left + rect.width / 2 - w / 2));
    const y = rect.top - h - 10 < 8 ? rect.bottom + 10 : rect.top - h - 10;
    host.style.transform = `translate(${Math.round(x)}px,${Math.round(y)}px)`;
  }
  const uid = () => (crypto.randomUUID ? crypto.randomUUID() : Date.now().toString(36) + Math.random().toString(36).slice(2)).replace(/[^a-z0-9-]/gi, '').slice(0, 36);
  function add(color) {
    const sel = getSelection();
    if (!current?.range || !sel) return hide();
    const range = current.range, text = range.toString();
    const before = document.createRange(); before.setStart(document.body, 0); before.setEnd(range.startContainer, range.startOffset);
    const start = before.toString().length, full = bodyText();
    const h = { id: uid(), text, prefix: full.slice(Math.max(0, start - 48), start), suffix: full.slice(start + text.length, start + text.length + 48), color };
    if (wrap(range, h.id, color)) { saved.set(h.id, h); shown.add(h.id); post('page28-hl-add', h); }
    sel.removeAllRanges(); hide();
  }
  function recolor(h, color) { h.color = color; marks(h.id).forEach(m => { m.dataset.orbitColor = color; paint(m, color); }); post('page28-hl-color', { id: h.id, color }); hide(); }
  function removeMark(h) { saved.delete(h.id); unwrap(h.id); post('page28-hl-remove', { id: h.id }); hide(); }

  const hello = () => post('page28-hello');
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', hello, { once: true }); else hello();
  if (!cfg.highlighter) return;
  addEventListener('mouseup', e => {
    if (!e.isTrusted || e.button !== 0 || host?.contains(e.target)) return;
    setTimeout(safe(() => {
      const mark = e.target?.closest?.('orbit-mark');
      const sel = getSelection();
      if (mark && (!sel || sel.isCollapsed)) {
        const h = saved.get(mark.dataset.orbitId) || { id: mark.dataset.orbitId, color: mark.dataset.orbitColor };
        current = { mark: h }; show(mark.getBoundingClientRect(), h); return;
      }
      if (!sel || sel.isCollapsed || !sel.rangeCount) return hide();
      const range = sel.getRangeAt(0), text = range.toString();
      const anchor = range.commonAncestorContainer.nodeType === 3 ? range.commonAncestorContainer.parentNode : range.commonAncestorContainer;
      if (text.trim().length < 2 || text.length > 2000 || anchor?.closest?.('input,textarea,select,[contenteditable],[contenteditable] *')) return hide();
      current = { range: range.cloneRange() };
      show(range.getBoundingClientRect(), null);
    }), 10);
  }, true);
  addEventListener('mousedown', e => { if (host && !host.contains(e.target)) hide(); }, true);
  addEventListener('keydown', e => { if (e.key === 'Escape') hide(); }, true);
  addEventListener('scroll', () => hide(), { passive: true, capture: true });
}
