// Orbit 0.26 — widgets on the new tab page. Each widget sits in a corner;
// drag it to another corner (or use the arrow keys on a focused widget).
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const start = $('#start-page');
  if (!start) return;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const lang = () => document.documentElement.dataset.uiLanguage || document.documentElement.lang || 'en';
  const CORNERS = ['tl', 'tr', 'bl', 'br'];

  const root = el('div'); root.id = 'widgets27'; root.hidden = true;
  const corners = {};
  for (const c of CORNERS) {
    const drop = el('div', 'w27-drop'); drop.dataset.corner = c; drop.setAttribute('aria-hidden', 'true'); root.append(drop);
  }
  for (const c of CORNERS) { const box = el('div', 'w27-corner'); box.dataset.corner = c; corners[c] = box; root.append(box); }
  start.append(root);

  let state = null, sig = '', drag = null, swallow = 0;

  const ICONS = {
    clock: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg>',
    weather: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M7 18h10a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.1 11 3.5 3.5 0 0 0 7 18z"/></svg>',
    time: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M5 3h14M5 21h14M7 3c0 5 10 5 10 9s-10 4-10 9M17 3c0 5-10 5-10 9"/></svg>',
    blocked: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="M9 12l2 2 4-4"/></svg>'
  };
  const NAMES = { clock: 'Zegar', weather: 'Pogoda', time: 'Czas na stronach', blocked: 'Zablokowane reklamy i trackery' };

  function weatherLook(code, day) {
    if (code === 0) return [day ? '☀️' : '🌙', 'Bezchmurnie'];
    if (code <= 2) return [day ? '🌤️' : '☁️', 'Przeważnie pogodnie'];
    if (code === 3) return ['☁️', 'Pochmurno'];
    if (code === 45 || code === 48) return ['🌫️', 'Mgła'];
    if (code >= 51 && code <= 57) return ['🌦️', 'Mżawka'];
    if (code >= 61 && code <= 67) return ['🌧️', 'Deszcz'];
    if (code >= 71 && code <= 77) return ['🌨️', 'Śnieg'];
    if (code >= 80 && code <= 82) return ['🌦️', 'Przelotny deszcz'];
    if (code === 85 || code === 86) return ['🌨️', 'Przelotny śnieg'];
    if (code >= 95) return ['⛈️', 'Burza'];
    return ['🌡️', 'Pogoda'];
  }
  const fmtNum = n => new Intl.NumberFormat(lang()).format(n || 0);
  const fmtTemp = (c, f) => c == null ? '–' : Math.round(f ? c * 9 / 5 + 32 : c) + '°';
  function fmtDuration(sec) {
    const m = Math.round((sec || 0) / 60);
    const h = Math.floor(m / 60);
    return h ? `${h} h ${m % 60} min` : `${m} min`;
  }

  const SHORT = { blocked: 'Ochrona' };
  function label(kind) {
    const l = el('div', 'w27-label'); l.innerHTML = ICONS[kind]; l.append(document.createTextNode(t(SHORT[kind] || NAMES[kind]))); return l;
  }

  function clockBody(card) {
    const now = new Date();
    const big = card.querySelector('.w27-big') || card.appendChild(el('div', 'w27-big'));
    const sub = card.querySelector('.w27-sub') || card.appendChild(el('div', 'w27-sub'));
    big.textContent = now.toLocaleTimeString(lang(), { hour: '2-digit', minute: '2-digit' });
    const date = now.toLocaleDateString(lang(), { weekday: 'long', day: 'numeric', month: 'long' });
    sub.textContent = date[0].toLocaleUpperCase(lang()) + date.slice(1);
  }

  function build(kind, x) {
    const card = el('div', 'w27-card'); card.dataset.widget = kind; card.tabIndex = 0;
    card.setAttribute('role', 'group'); card.setAttribute('aria-label', t(NAMES[kind]));
    card.title = t('Przeciągnij do innego rogu');
    if (kind !== 'clock') card.append(label(kind));
    if (kind === 'clock') clockBody(card);
    if (kind === 'weather') {
      const w = x.weather, city = x.widgets.city, f = x.widgets.fahrenheit;
      if (!city) {
        card.append(el('div', 'w27-sub', t('Wybierz miasto, aby zobaczyć pogodę.')));
        const b = el('button', 'w27-action', t('Wybierz miasto')); b.type = 'button'; b.onclick = () => act('appearance'); card.append(b);
      } else if (!w || w.temp == null) {
        card.append(el('div', 'w27-sub', w?.error ? t('Nie udało się pobrać pogody.') : t('Pobieranie pogody…')));
        if (w?.error) { const b = el('button', 'w27-action', t('Spróbuj ponownie')); b.type = 'button'; b.onclick = () => act('weather27-refresh'); card.append(b); }
      } else {
        const [icon, desc] = weatherLook(w.code, w.day);
        const row = el('div', 'w27-weather');
        row.append(el('span', 'w27-icon', icon));
        const right = el('div'); right.append(el('div', 'w27-big', fmtTemp(w.temp, f)));
        const place = el('div', 'w27-sub', city.name); place.dataset.userContent = 'true';
        right.append(place); row.append(right); card.append(row);
        let line = t(desc);
        if (w.high != null && w.low != null) line += ` · ${fmtTemp(w.high, f)} / ${fmtTemp(w.low, f)}`;
        card.append(el('div', 'w27-sub', line));
      }
    }
    if (kind === 'time') {
      const tm = x.time || { total: 0, top: [] };
      card.append(el('div', 'w27-big', fmtDuration(tm.total)));
      card.append(el('div', 'w27-sub', t('dzisiaj w przeglądarce')));
      const max = Math.max(1, ...tm.top.map(h => h.seconds));
      for (const h of tm.top) {
        const row = el('div', 'w27-row'); const host = el('span', '', h.host); host.dataset.userContent = 'true';
        row.append(host, el('b', '', fmtDuration(h.seconds))); card.append(row);
        const bar = el('div', 'w27-bar'); const fill = el('i'); fill.style.width = Math.max(4, h.seconds / max * 100) + '%'; bar.append(fill); card.append(bar);
      }
    }
    if (kind === 'blocked') {
      const b = x.blocked || {};
      card.append(el('div', 'w27-big', fmtNum((b.ads || 0) + (b.trackers || 0))));
      card.append(el('div', 'w27-sub', t('zablokowane dzisiaj')));
      const split = el('div', 'w27-split');
      for (const [n, name] of [[b.ads, 'Reklamy'], [b.trackers, 'Trackery'], [b.all, 'Łącznie']]) { const d = el('div'); d.append(el('b', '', fmtNum(n)), document.createTextNode(t(name))); split.append(d); }
      card.append(split);
    }
    card.addEventListener('pointerdown', down);
    card.addEventListener('keydown', key);
    card.addEventListener('click', e => { if (Date.now() - swallow < 300) { e.preventDefault(); e.stopPropagation(); } }, true);
    return card;
  }

  function render(s) {
    state = s;
    const x = s?.x27;
    const show = Boolean(x) && s.tabs?.find(tab => tab.id === s.activeId)?.url === 'orbit://newtab';
    root.hidden = !show;
    if (!show || drag) return;
    const visible = x.widgets.items.filter(i => i.on && !(i.id === 'time' && !x.time));
    const key = JSON.stringify([x.widgets, x.weather, x.time, x.blocked, lang(), Math.floor(Date.now() / 60000)]);
    if (key === sig) return;
    sig = key;
    for (const c of CORNERS) corners[c].replaceChildren();
    for (const item of visible) corners[item.corner].append(build(item.id, x));
  }

  setInterval(() => { if (!root.hidden) for (const c of root.querySelectorAll('.w27-card[data-widget=clock]')) clockBody(c); }, 1000);

  /* ---------- moving widgets ---------- */
  const fixedLayout = () => getComputedStyle(corners.tl).position !== 'static';
  function save(id, corner, before) {
    const items = state.x27.widgets.items.map(i => ({ ...i }));
    const me = items.splice(items.findIndex(i => i.id === id), 1)[0];
    me.corner = corner; me.on = true;
    let at = before ? items.findIndex(i => i.id === before) : -1;
    if (at < 0) { at = items.length; for (let k = items.length - 1; k >= 0; k--) if (items[k].corner === corner) { at = k + 1; break; } }
    items.splice(at, 0, me);
    state.x27.widgets.items = items; sig = '';
    render(state);
    act('widgets27', { items });
  }
  function cornerAt(x, y) {
    const r = start.getBoundingClientRect();
    return (y < r.top + r.height / 2 ? 't' : 'b') + (x < r.left + r.width / 2 ? 'l' : 'r');
  }
  /** the widget the dragged one goes before, in DOM order of the corner */
  function beforeIn(corner, y, self) {
    const cards = [...corners[corner].querySelectorAll('.w27-card')].filter(c => c !== self);
    const bottom = corner[0] === 'b';
    for (const c of cards) {
      const r = c.getBoundingClientRect(), mid = r.top + r.height / 2;
      if (bottom ? y > mid : y < mid) return c.dataset.widget;
    }
    return null;
  }
  function down(e) {
    if (e.button !== 0 || e.target.closest('button') || !fixedLayout()) return;
    const card = e.currentTarget;
    drag = { card, id: card.dataset.widget, x: e.clientX, y: e.clientY, started: false, pointer: e.pointerId };
    card.setPointerCapture(e.pointerId);
    card.addEventListener('pointermove', move);
    card.addEventListener('pointerup', up);
    card.addEventListener('pointercancel', up);
  }
  function move(e) {
    if (!drag) return;
    const { card } = drag;
    if (!drag.started) {
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return;
      drag.started = true;
      const r = card.getBoundingClientRect();
      drag.dx = drag.x - r.left; drag.dy = drag.y - r.top;
      drag.ghost = el('div', 'w27-ghost'); drag.ghost.style.height = r.height + 'px';
      card.before(drag.ghost);
      card.style.width = r.width + 'px';
      card.classList.add('w27-dragging');
      root.classList.add('w27-dragging-on');
    }
    card.style.left = (e.clientX - drag.dx) + 'px';
    card.style.top = (e.clientY - drag.dy) + 'px';
    const corner = cornerAt(e.clientX, e.clientY);
    for (const d of root.querySelectorAll('.w27-drop')) d.classList.toggle('w27-target', d.dataset.corner === corner);
    const before = beforeIn(corner, e.clientY, card);
    const target = before ? corners[corner].querySelector(`[data-widget="${before}"]`) : null;
    if (target) target.before(drag.ghost); else corners[corner].append(drag.ghost);
  }
  function up(e) {
    const d = drag; drag = null;
    if (!d) return;
    const { card } = d;
    card.removeEventListener('pointermove', move); card.removeEventListener('pointerup', up); card.removeEventListener('pointercancel', up);
    root.classList.remove('w27-dragging-on');
    for (const x of root.querySelectorAll('.w27-drop')) x.classList.remove('w27-target');
    if (!d.started) return;
    swallow = Date.now();
    const corner = cornerAt(e.clientX, e.clientY);
    const before = beforeIn(corner, e.clientY, card);
    d.ghost?.remove();
    card.classList.remove('w27-dragging'); card.style.cssText = '';
    if (e.type === 'pointercancel') { sig = ''; render(state); return; }
    save(d.id, corner, before);
    requestAnimationFrame(() => root.querySelector(`[data-widget="${d.id}"]`)?.focus({ preventScroll: true }));
  }
  function key(e) {
    const card = e.currentTarget, item = state?.x27?.widgets.items.find(i => i.id === card.dataset.widget);
    if (!item) return;
    let [v, h] = item.corner;
    if (e.key === 'ArrowUp') v = 't'; else if (e.key === 'ArrowDown') v = 'b'; else if (e.key === 'ArrowLeft') h = 'l'; else if (e.key === 'ArrowRight') h = 'r'; else return;
    e.preventDefault();
    if (v + h === item.corner) return;
    save(item.id, v + h, null);
    requestAnimationFrame(() => root.querySelector(`[data-widget="${item.id}"]`)?.focus({ preventScroll: true }));
  }

  api.onState(render);
})();
