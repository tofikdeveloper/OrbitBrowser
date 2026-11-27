// Orbit 0.22 — bookmarks bar like in other browsers: folders with drop-down
// lists, an overflow » button, "All bookmarks", a + button and a right-click
// menu for managing bookmarks.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const bar = $('.bookmarks-bar');
  if (!bar) return;
  const svg = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.append(u); return s; };
  const rect = el => { const r = el.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };

  const list = document.createElement('div'); list.id = 'bm22'; list.setAttribute('role', 'toolbar');
  const more = document.createElement('button'); more.id = 'bm22-more'; more.type = 'button'; more.hidden = true; more.append(svg('next'));
  const add = document.createElement('button'); add.id = 'bm22-add'; add.type = 'button'; add.append(svg('plus'));
  const all = document.createElement('button'); all.id = 'bm22-all'; all.type = 'button'; all.append(svg('folder'), document.createElement('span'));
  const empty = document.createElement('span'); empty.id = 'bm22-empty';
  $('#bookmarks')?.after(list, empty, more, add, all);

  let entries = [], sig = '', overflowFrom = -1;
  let current = null, openedPath = null;
  const ownRoute = () => ['bookmark-folder', 'bookmark-menu'].includes(current?.appPanel?.route);
  function labels() {
    more.title = t('Więcej zakładek'); more.setAttribute('aria-label', more.title);
    add.title = t('Dodaj tę stronę do paska zakładek'); add.setAttribute('aria-label', add.title);
    all.title = t('Wszystkie zakładki'); all.querySelector('span').textContent = t('Wszystkie zakładki');
    empty.textContent = t('Zakładki pojawią się tutaj. Kliknij ☆ albo +, aby dodać stronę.');
  }
  function button(entry, i) {
    const b = document.createElement('button');
    b.type = 'button'; b.className = 'bm22-item ' + entry.kind; b.dataset.index = i;
    const text = document.createElement('span'); text.textContent = entry.title || entry.url; text.dataset.userContent = 'true';
    if (entry.kind === 'folder') {
      b.append(svg('folder'), text);
      b.title = `${entry.title} (${entry.count})`;
      b.addEventListener('click', () => { if (current?.appPanel?.route === 'bookmark-folder' && openedPath === entry.path) { openedPath = null; act('app-close'); return; } openedPath = entry.path; act('bm22-folder', { path: entry.path, rect: rect(b) }); });
    } else {
      const mark = document.createElement('span'); mark.className = 'bookmark-favicon'; window.OrbitFavicon?.set(mark, entry.url);
      b.append(mark, text); b.title = `${entry.title}\n${entry.url}`;
      b.addEventListener('click', e => act('bm22-open', { url: entry.url, mode: e.ctrlKey || e.metaKey ? 'background' : e.shiftKey ? 'tab' : 'current' }));
      b.addEventListener('auxclick', e => { if (e.button === 1) { e.preventDefault(); act('bm22-open', { url: entry.url, mode: 'background' }); } });
    }
    b.addEventListener('contextmenu', e => { e.preventDefault(); e.stopPropagation(); act('bm22-menu', { at: [e.clientX, e.clientY], kind: entry.kind, url: entry.url, path: entry.path }); });
    return b;
  }
  function fit() {
    const items = [...list.children];
    items.forEach(b => { b.hidden = false; });
    overflowFrom = -1;
    const limit = list.getBoundingClientRect().right;
    for (const b of items) {
      if (b.getBoundingClientRect().right > limit + 1) { overflowFrom = Number(b.dataset.index); break; }
    }
    if (overflowFrom >= 0) items.forEach(b => { if (Number(b.dataset.index) >= overflowFrom) b.hidden = true; });
    more.hidden = overflowFrom < 0;
  }
  function render(s) {
    if (!s) return;
    const wasOwn = ownRoute(); current = s; if (wasOwn && !ownRoute()) openedPath = null;
    const next = s.bar22 || [];
    const lang = document.documentElement.lang;
    const key = JSON.stringify(next) + lang;
    if (key === sig) return;
    sig = key; entries = next;
    labels();
    list.replaceChildren(...entries.map(button));
    empty.hidden = entries.length > 0;
    add.hidden = Boolean(s.incognito);
    requestAnimationFrame(fit);
  }
  more.addEventListener('click', () => { if (overflowFrom >= 0) act('bm22-overflow', { from: overflowFrom, rect: rect(more) }); });
  add.addEventListener('click', () => act('bm22-add-page'));
  all.addEventListener('click', () => act('navigate', 'orbit://bookmarks'));
  bar.addEventListener('contextmenu', e => { if (e.defaultPrevented) return; e.preventDefault(); act('bm22-menu', { at: [e.clientX, e.clientY], kind: 'bar' }); });
  // Clicking anywhere else in the window (also on the new tab page, which lives in
  // this shell and never moves focus to a web page) closes the bookmark pop-ups.
  document.addEventListener('pointerdown', e => {
    if (!ownRoute()) return;
    if (e.target.closest?.('#bm22 .bm22-item.folder, #bm22-more')) return;
    act('app-close');
  }, true);
  addEventListener('keydown', e => { if (e.key === 'Escape' && ownRoute()) act('app-close'); }, true);
  new ResizeObserver(() => fit()).observe(list);
  api.onState(render);
  act('ui-state').then(render);
})();
