// Orbit 0.23 — back/forward history list, startup and download settings,
// bookmark export.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.append(u); return s; };
  const page = () => document.body.dataset.page;
  let sig = '';

  function navHistory(s) {
    const root = $('#page-nav-history'); if (!root) return;
    const nav = s.x23?.nav; if (!nav) return;
    const key = JSON.stringify(nav) + document.documentElement.lang;
    if (key === sig) return; sig = key;
    const box = el('div', 'bm22-menu n23-menu'); box.setAttribute('role', 'menu');
    for (const item of nav.items || []) {
      const row = el('button', 'bm22-row'); row.type = 'button'; row.setAttribute('role', 'menuitem');
      const mark = el('span', 'bookmark-favicon'); window.OrbitFavicon?.set(mark, item.url);
      const name = el('span', '', item.title || item.url); name.dataset.userContent = 'true';
      row.append(mark, name); row.title = item.url;
      row.addEventListener('click', () => act('nav23-go', item.id));
      box.append(row);
    }
    box.append(el('hr'));
    const all = el('button', 'bm22-row back'); all.type = 'button'; all.append(glyph('history'), el('span', '', t('Pokaż pełną historię')));
    all.addEventListener('click', () => { act('app-close'); act('navigate', 'orbit://history'); });
    box.append(all);
    root.replaceChildren(box);
    box.querySelector('button')?.focus();
  }

  const PERMS = {
    camera: ['camera', 'Używać kamery'], microphone: ['volume', 'Używać mikrofonu'], geolocation: ['globe', 'Znać Twoją lokalizację'],
    notifications: ['info', 'Wyświetlać powiadomienia'], clipboard: ['paste', 'Odczytywać schowek'], downloads: ['download', 'Pobierać wiele plików'],
    files: ['folder', 'Edytować pliki na komputerze'], fonts: ['type', 'Używać czcionek z komputera'], midi: ['control', 'Sterować urządzeniami MIDI'],
    windows: ['grid', 'Zarządzać oknami na ekranach'], sensors: ['cpu', 'Używać czujników ruchu']
  };
  let permSig = '';
  function permission(s) {
    const root = $('#page-permission23'); if (!root) return;
    const p = s.x23?.permission;
    const key = JSON.stringify(p) + document.documentElement.lang;
    if (key === permSig) return; permSig = key;
    if (!p) { root.replaceChildren(); return; }
    const [icon, label] = PERMS[p.kind] || ['shield', p.kind];
    const box = el('div', 'p23');
    const head = el('div', 'p23-head');
    const host = el('strong', '', (() => { try { return new URL(p.origin).host; } catch { return p.origin; } })()); host.dataset.userContent = 'true';
    head.append(host, el('span', '', t('chce:')));
    const what = el('div', 'p23-what'); what.append(glyph(icon), el('span', '', t(label)));
    const buttons = el('div', 'p23-buttons');
    const deny = el('button', 'p23-deny', t('Blokuj')), allow = el('button', 'p23-allow', t('Zezwól'));
    deny.type = allow.type = 'button';
    deny.addEventListener('click', () => act('perm23-answer', { req: p.req, state: 'deny' }));
    allow.addEventListener('click', () => act('perm23-answer', { req: p.req, state: 'allow' }));
    buttons.append(deny, allow);
    const later = el('button', 'p23-later', t('Zapytaj później')); later.type = 'button';
    later.addEventListener('click', () => act('perm23-answer', { req: p.req, state: 'ask' }));
    box.append(head, what, buttons, later);
    root.replaceChildren(box);
    allow.focus();
  }

  function settings(s) {
    const anchor = $('#search-engine')?.closest('.setting-row');
    if (anchor && !$('#s23-startup')) {
      const row = el('div', 'setting-row');
      row.innerHTML = `<div><h3>${t('Po uruchomieniu')}</h3><p>${t('Co Orbit ma zrobić z kartami z poprzedniej sesji.')}</p></div><select id="s23-startup" aria-label="${t('Po uruchomieniu')}"><option value="ask">${t('Zapytaj, czy przywrócić karty')}</option><option value="restore">${t('Przywróć poprzednie karty')}</option><option value="newtab">${t('Otwórz nową kartę')}</option></select>`;
      const dl = el('div', 'setting-row');
      dl.innerHTML = `<div><h3>${t('Pytaj, gdzie zapisać plik')}</h3><p>${t('Przed każdym pobieraniem pokaż okno wyboru folderu i nazwy pliku.')}</p></div><button class="switch" role="switch" id="s23-ask" aria-label="${t('Pytaj, gdzie zapisać plik')}"><span></span></button>`;
      anchor.after(row, dl);
      $('#s23-startup').addEventListener('change', e => act('preferences', { startup: e.target.value }));
      $('#s23-ask').addEventListener('click', e => act('preferences', { askDownload: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
      const anim = el('div', 'setting-row'); anim.id = 's24-anim-row';
      anim.innerHTML = `<div><h3>${t('Animacja przy uruchomieniu')}</h3><p>${t('Napis Orbit pojawia się na pulpicie podczas startu przeglądarki.')}</p></div><button class="switch" role="switch" id="s24-anim" aria-label="${t('Animacja przy uruchomieniu')}"><span></span></button>`;
      ($('#s23-ask')?.closest('.setting-row') || dl).after(anim);
      $('#s24-anim').addEventListener('click', e => act('preferences', { startupAnimation: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
    }
    const sel = $('#s23-startup'); if (sel && document.activeElement !== sel) sel.value = s.preferences?.startup || 'ask';
    $('#s23-ask')?.setAttribute('aria-checked', String(s.preferences?.askDownload === true));
    $('#s24-anim')?.setAttribute('aria-checked', String(s.preferences?.startupAnimation !== false));
  }

  function bookmarks() {
    const head = $('#page-bookmarks h1'); if (!head || $('#b23-export')) return;
    const b = el('button', 'b23-export'); b.id = 'b23-export'; b.type = 'button';
    b.append(glyph('download'), el('span', '', t('Eksportuj do HTML')));
    b.title = t('Zapisz zakładki w pliku HTML, który zaimportuje każda przeglądarka');
    b.addEventListener('click', () => act('bookmarks-export'));
    head.after(b);
  }

  function render(s) {
    if (!s) return;
    const p = page();
    if (p === 'nav-history') navHistory(s);
    else if (p === 'permission23') permission(s);
    else if (p === 'settings') settings(s);
    else if (p === 'bookmarks') bookmarks();
  }
  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { const r = route(...args); sig = ''; permSig = ''; if (args[3]) render(args[3]); return r; };
  api.onState(render);
  addEventListener('keydown', e => {
    if (page() === 'permission23' && e.key === 'Escape') { document.querySelector('.p23-later')?.click(); return; }
    if (page() !== 'nav-history') return;
    if (e.key === 'Escape') act('app-close');
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const rows = [...document.querySelectorAll('#page-nav-history .bm22-row')]; const i = rows.indexOf(document.activeElement);
      rows[(i + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length]?.focus(); e.preventDefault();
    }
  });
})();
