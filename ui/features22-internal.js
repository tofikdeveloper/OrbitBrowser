// Orbit 0.22 — bookmark folder list, bookmark right-click menu, search
// suggestion setting and the import page with real browser icons.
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
  let state = null, sig = '';

  /* ---------- folder drop-down ---------- */
  function folder(s) {
    const root = $('#page-bookmark-folder'); if (!root) return;
    const m = s.x22?.menu; if (!m) return;
    const key = JSON.stringify(m) + document.documentElement.lang;
    if (key === sig) return; sig = key;
    const box = el('div', 'bm22-menu'); box.setAttribute('role', 'menu');
    const path = m.path || '';
    if (path.includes('/')) {
      const back = el('button', 'bm22-row back'); back.type = 'button'; back.append(glyph('back'), el('span', '', path.split('/').slice(0, -1).join(' › ')));
      back.addEventListener('click', () => act('bm22-folder', { path: path.split('/').slice(0, -1).join('/') }));
      box.append(back, el('hr'));
    }
    let links = 0;
    for (const item of m.items || []) {
      const row = el('button', 'bm22-row ' + item.kind); row.type = 'button'; row.setAttribute('role', 'menuitem');
      if (item.kind === 'folder') {
        const name = el('span', '', item.title); name.dataset.userContent = 'true';
        row.append(glyph('folder'), name, el('small', '', String(item.count)), glyph('next'));
        row.addEventListener('click', () => act('bm22-folder', { path: item.path }));
      } else {
        links++;
        const mark = el('span', 'bookmark-favicon'); window.OrbitFavicon?.set(mark, item.url);
        const name = el('span', '', item.title || item.url); name.dataset.userContent = 'true';
        row.append(mark, name); row.title = item.url;
        row.addEventListener('click', e => act('bm22-open', { url: item.url, mode: e.ctrlKey ? 'background' : e.shiftKey ? 'tab' : 'current' }));
        row.addEventListener('auxclick', e => { if (e.button === 1) { e.preventDefault(); act('bm22-open', { url: item.url, mode: 'background' }); } });
      }
      box.append(row);
    }
    if (!(m.items || []).length) box.append(el('p', 'bm22-none', t('Ten folder jest pusty.')));
    if (links > 1 && m.overflow == null) {
      box.append(el('hr'));
      const allBtn = el('button', 'bm22-row'); allBtn.type = 'button'; allBtn.append(glyph('tabs'), el('span', '', `${t('Otwórz wszystkie')} (${Math.min(links, 20)})`));
      allBtn.addEventListener('click', () => act('bm22-open-all', path));
      box.append(allBtn);
    }
    root.replaceChildren(box);
  }

  /* ---------- right-click menu ---------- */
  let confirmDelete = false, renaming = false;
  function menu(s) {
    const root = $('#page-bookmark-menu'); if (!root) return;
    const c = s.x22?.ctx; if (!c) return;
    const key = JSON.stringify([c, s.x22.barShown, confirmDelete, renaming]) + document.documentElement.lang;
    if (key === sig) return; sig = key;
    const box = el('div', 'am19 bm22-ctx'); box.setAttribute('role', 'menu');
    const item = (icon, label, fn, cls = '') => { const b = el('button', cls); b.type = 'button'; b.setAttribute('role', 'menuitem'); b.append(glyph(icon), el('span', '', label)); b.addEventListener('click', fn); box.append(b); return b; };
    if (c.kind === 'link') {
      item('tabs', t('Otwórz w nowej karcie'), () => act('bm22-open', { url: c.url, mode: 'tab' }));
      item('next', t('Otwórz w tle'), () => act('bm22-open', { url: c.url, mode: 'background' }));
      item('eye-off', t('Otwórz w oknie prywatnym'), () => act('bm22-open', { url: c.url, mode: 'private' }));
      item('eye', t('Podgląd linku'), () => { act('app-close'); act('peek-link', c.url); });
      box.append(el('hr'));
      item('edit', t('Edytuj…'), () => act('bm22-edit', c.url));
      item('copy', t('Kopiuj adres'), () => act('bm22-copy', c.url));
      item('trash', t('Usuń'), () => act('bm22-delete', c.url), 'danger');
    } else if (c.kind === 'folder') {
      item('tabs', `${t('Otwórz wszystkie')} (${Math.min(c.count || 0, 20)})`, () => act('bm22-open-all', c.path));
      if (renaming) {
        const form = el('form', 'bm22-rename');
        const input = el('input'); input.value = c.title || ''; input.maxLength = 80; input.setAttribute('aria-label', t('Nazwa folderu'));
        form.append(input); form.addEventListener('submit', e => { e.preventDefault(); act('bm22-folder-rename', { path: c.path, name: input.value }); });
        box.append(form); setTimeout(() => { input.focus(); input.select(); }, 0);
      } else item('edit', t('Zmień nazwę…'), () => { renaming = true; menu(state); });
      item('trash', confirmDelete ? `${t('Kliknij ponownie, aby usunąć')} (${c.count})` : t('Usuń folder'), () => {
        if (confirmDelete) act('bm22-folder-delete', c.path); else { confirmDelete = true; menu(state); }
      }, 'danger');
    }
    if (c.kind !== 'bar') box.append(el('hr'));
    if (c.canAdd) item('star', t('Dodaj tę stronę'), () => act('bm22-add-page'));
    if (renaming === 'new') {
      const form = el('form', 'bm22-rename');
      const input = el('input'); input.placeholder = t('Nazwa folderu'); input.maxLength = 80; input.setAttribute('aria-label', t('Nazwa folderu'));
      form.append(input); form.addEventListener('submit', e => { e.preventDefault(); act('bm22-folder-new', input.value); });
      box.append(form); setTimeout(() => input.focus(), 0);
    } else if (c.canAdd) item('folder', t('Dodaj tę stronę do nowego folderu…'), () => { renaming = 'new'; menu(state); });
    const toggle = item(s.x22.barShown ? 'check' : 'star', t('Pokaż pasek zakładek'), () => act('bm22-toggle-bar'));
    toggle.setAttribute('role', 'menuitemcheckbox'); toggle.setAttribute('aria-checked', String(Boolean(s.x22.barShown)));
    if (!s.x22.barShown) toggle.querySelector('svg').style.visibility = 'hidden';
    item('book', t('Menedżer zakładek'), () => { act('app-close'); act('navigate', 'orbit://bookmarks'); });
    root.replaceChildren(box);
  }

  /* ---------- settings: Google suggestions ---------- */
  function settings(s) {
    const kw = [...document.querySelectorAll('#page-settings .setting-row')].find(r => r.querySelector('code'));
    if (kw && !$('#s22-suggest')) {
      const row = el('div', 'setting-row');
      row.innerHTML = `<div><h3>${t('Podpowiedzi wyszukiwania Google')}</h3><p>${t('Podczas pisania na pasku adresu pokazuj podpowiedzi z Google, tak jak w Chrome. Wpisywany tekst jest wysyłany do Google.')}</p></div><button class="switch" role="switch" id="s22-suggest" aria-label="${t('Podpowiedzi wyszukiwania Google')}"><span></span></button>`;
      kw.before(row);
      $('#s22-suggest').addEventListener('click', e => act('preferences', { searchSuggest: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
    }
    $('#s22-suggest')?.setAttribute('aria-checked', String(s.preferences?.searchSuggest !== false));
  }

  /* ---------- import: real browser icons ---------- */
  function importIcons(s) {
    const sources = s.import?.sources || [];
    const cards = document.querySelectorAll('#i20-sources .i20-source');
    cards.forEach((card, i) => {
      const src = sources[i], logo = card.querySelector('.i20-logo');
      if (!src?.icon || !logo || logo.dataset.icon22 === src.icon) return;
      logo.dataset.icon22 = src.icon; logo.textContent = ''; logo.classList.add('real');
      const img = el('img'); img.src = src.icon; img.alt = ''; logo.append(img);
    });
    const art = document.querySelector('.i20-art');
    if (art) {
      const icons = [...new Map(sources.filter(x => x.icon).map(x => [x.browserName, x.icon])).values()].slice(0, 3);
      const key = icons.join('|');
      if (art.dataset.icons22 !== key) {
        art.dataset.icons22 = key;
        art.querySelectorAll('.i22-real').forEach(n => n.remove());
        art.classList.toggle('has-real', icons.length > 0);
        const arrow = art.querySelector('.i20-arrow');
        icons.forEach((src, i) => { const img = el('img', 'i22-real'); img.src = src; img.alt = ''; img.style.setProperty('--i', i); arrow?.before(img); });
      }
      const orbit = art.querySelector('.i20-orbit');
      if (orbit && !orbit.querySelector('img')) { orbit.replaceChildren(); orbit.classList.add('real'); const img = el('img'); img.src = 'https://orbit.assets/icon.png'; img.alt = 'Orbit'; orbit.append(img); }
    }
    const what = $('#i20-logo'), cur = sources.find(x => x.id === s.import?.scan?.id);
    if (what && cur?.icon && !what.querySelector('img')) { what.textContent = ''; what.classList.add('real'); const img = el('img'); img.src = cur.icon; img.alt = ''; what.append(img); }
    else if (what && !cur?.icon) what.classList.remove('real');
  }

  /* ---------- browser menu: an icon on every row ---------- */
  function menuIcons() {
    for (const row of document.querySelectorAll('#browser-menu .menu-row[data-icon22]')) {
      const svg = row.querySelector(':scope > svg');
      const want = row.dataset.icon22;
      if (svg?.dataset.icon22 === want) continue;
      svg?.remove();
      const g = glyph(want); g.dataset.icon22 = want; row.prepend(g);
    }
  }
  setTimeout(menuIcons, 0); setTimeout(menuIcons, 600);

  /* ---------- first-run setup: animated steps, import with browser cards ---------- */
  const NAMES = { en: 'Personal', pl: 'Osobisty', es: 'Personal', ru: 'Личный', de: 'Persönlich' };
  let setupStep = -1, setupBound = false, discovered = false, picked = '', importing = false, imported = null;
  function setupLang() {
    const name = $('#setup-name16'), lang = $('#setup-language16')?.value || document.documentElement.lang;
    if (!name || !NAMES[lang] || document.activeElement === name) return;
    if (Object.values(NAMES).includes(name.value.trim()) && name.value !== NAMES[lang]) {
      name.value = NAMES[lang]; name.dispatchEvent(new Event('input', { bubbles: true }));
    }
    name.placeholder = NAMES[lang];
  }
  function setupAnimate() {
    const shown = document.querySelector('#setup-form16 [data-setup-step]:not([hidden])');
    if (!shown) return;
    const n = Number(shown.dataset.setupStep);
    if (n === setupStep) return;
    const dir = n > setupStep ? 'next' : 'back';
    setupStep = n;
    shown.classList.remove('x22-in'); void shown.offsetWidth;
    shown.dataset.dir = dir;
    [...shown.children].forEach((c, i) => c.style.setProperty('--i', i));
    shown.classList.add('x22-in');
    const nav = $('#setup-progress16');
    if (nav) nav.style.setProperty('--progress', String(n / 4));
    document.querySelectorAll('#setup-progress16 [data-progress-step]').forEach(st => {
      const b = st.querySelector('b'), k = Number(st.dataset.progressStep);
      if (!b) return;
      const want = k < n ? 'done' : String(k + 1);
      if (b.dataset.x22 === want) return;
      b.dataset.x22 = want;
      if (k < n) { b.replaceChildren(glyph('check')); b.classList.add('x22-pop'); }
      else { b.textContent = String(k + 1); b.classList.remove('x22-pop'); }
    });
    if (n === 3 && !discovered) { discovered = true; act('import-sources'); }
  }
  function setupImport(s) {
    const section = document.querySelector('#setup-form16 [data-setup-step="3"]');
    if (!section || !s) return;
    let box = $('#x22-si');
    if (!box) {
      box = el('div', ''); box.id = 'x22-si';
      const art = el('div', 'x22-si-art'); art.id = 'x22-si-art';
      const list = el('div', 'x22-si-list'); list.id = 'x22-si-list'; list.setAttribute('role', 'list');
      const status = el('div', 'x22-si-status'); status.id = 'x22-si-status'; status.setAttribute('role', 'status');
      const go = el('button', 'button primary x22-si-go'); go.id = 'x22-si-go'; go.type = 'button'; go.hidden = true;
      go.addEventListener('click', async () => {
        if (!picked || importing) return;
        importing = true; imported = null; setupImport(state);
        try { await act('import-all', picked); } finally { importing = false; imported = picked; setupImport(state); }
      });
      const again = el('button', 'x22-si-again'); again.id = 'x22-si-again'; again.type = 'button';
      again.append(glyph('reload'), el('span', '', t('Szukaj ponownie')));
      again.addEventListener('click', () => { discovered = true; act('import-sources'); });
      box.append(art, list, status, go, again);
      section.querySelector('.x16-lead')?.after(box);
    }
    const sources = s.import?.sources || [];
    const art = $('#x22-si-art'), icons = [...new Map(sources.filter(x => x.icon).map(x => [x.browserName, x.icon])).values()].slice(0, 3);
    const artKey = icons.join('|') + '#' + sources.length;
    if (art.dataset.key !== artKey) {
      art.dataset.key = artKey; art.replaceChildren();
      const from = el('div', 'x22-si-from');
      if (icons.length) icons.forEach((src, i) => { const img = el('img'); img.src = src; img.alt = ''; img.style.setProperty('--i', i); from.append(img); });
      else { const ghost = el('span', 'x22-si-ghost'); ghost.append(glyph('globe')); from.append(ghost); }
      const flow = el('div', 'x22-si-flow'); for (let i = 0; i < 3; i++) flow.append(el('i'));
      const to = el('div', 'x22-si-to'); const me = el('img'); me.src = 'https://orbit.assets/icon.png'; me.alt = 'Orbit'; to.append(me);
      art.append(from, flow, to);
    }
    art.classList.toggle('busy', importing);
    const list = $('#x22-si-list');
    const done = imported && s.import?.result && !s.import?.error ? imported : '';
    const key = JSON.stringify(sources.map(x => [x.id, x.icon ? 1 : 0])) + picked + done + document.documentElement.lang;
    if (list.dataset.key !== key) {
      list.dataset.key = key; list.replaceChildren();
      sources.forEach((src, i) => {
        const card = el('button', 'x22-si-card'); card.type = 'button'; card.setAttribute('role', 'listitem');
        card.style.setProperty('--i', i);
        card.dataset.source = src.id;
        card.setAttribute('aria-pressed', String(src.id === picked));
        if (src.id === done) card.classList.add('done');
        const logo = el('span', 'x22-si-logo');
        if (src.icon) { const img = el('img'); img.src = src.icon; img.alt = ''; logo.append(img); }
        else { logo.textContent = (src.browserName || '?')[0]; logo.dataset.browser = (src.browserName || '').toLowerCase(); }
        const text = el('span', 'x22-si-text');
        const b = el('strong', '', src.browserName || src.name); b.setAttribute('translate', 'no');
        const sub = el('small', '', src.profile || ''); sub.dataset.userContent = 'true';
        text.append(b, sub);
        const mark = el('span', 'x22-si-mark'); mark.append(glyph('check'));
        card.append(logo, text, mark);
        card.addEventListener('click', () => {
          if (importing) return;
          picked = src.id; imported = null;
          act('import-preview', { id: src.id, bookmarks: true, history: true });
          setupImport(state);
        });
        list.append(card);
      });
    }
    const status = $('#x22-si-status'), go = $('#x22-si-go');
    const pv = s.import?.preview, res = s.import?.result, err = s.import?.error;
    let text = '', cls = '';
    if (!discovered) text = '';
    else if (!sources.length) text = t('Nie znaleziono przeglądarek na tym komputerze. Możesz pominąć ten krok.');
    else if (importing) { text = t('Przenoszenie danych…'); cls = 'busy'; }
    else if (err && picked) { text = err; cls = 'error'; }
    else if (done && res) { text = t('Gotowe! Przeniesiono {0} zakładek i {1} wpisów historii.').replace('{0}', res.bookmarks ?? 0).replace('{1}', res.history ?? 0); cls = 'ok'; }
    else if (picked && pv) text = t('Do przeniesienia: {0} zakładek i {1} wpisów historii.').replace('{0}', pv.bookmarks).replace('{1}', pv.history);
    else if (!picked) text = t('Wybierz przeglądarkę, z której chcesz przenieść dane.');
    if (status.textContent !== text) status.textContent = text;
    status.className = 'x22-si-status ' + cls;
    go.hidden = !picked || Boolean(done);
    go.disabled = importing;
    const label = importing ? t('Przenoszenie danych…') : t('Przenieś dane');
    if (go.textContent !== label) go.textContent = label;
  }
  function setup(s) {
    document.body.classList.add('x22-setup');
    if (!setupBound) {
      setupBound = true;
      const form = $('#setup-form16');
      if (form) new MutationObserver(setupAnimate).observe(form, { subtree: true, attributes: true, attributeFilter: ['hidden'] });
      $('#setup-language16')?.addEventListener('change', () => setTimeout(setupLang, 0));
    }
    setupLang(); setupAnimate(); setupImport(s);
  }

  function render(s) {
    if (!s) return; state = s;
    if (page() === 'welcome') setup(s);
    if (page() === 'menu') menuIcons();
    const p = page();
    if (p === 'bookmark-folder') folder(s);
    else if (p === 'bookmark-menu') menu(s);
    else if (p === 'settings') settings(s);
    else if (p === 'import') setTimeout(() => importIcons(s), 0);
  }
  function opened() { sig = ''; confirmDelete = false; renaming = false; }
  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { const r = route(...args); opened(); if (args[3]) render(args[3]); return r; };
  api.onState(render);
  addEventListener('keydown', e => { if (e.key === 'Escape' && ['bookmark-folder', 'bookmark-menu'].includes(page())) act('app-close'); });
})();
