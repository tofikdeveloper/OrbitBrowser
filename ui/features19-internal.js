(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const locale = () => window.OrbitI18n?.locale || 'pl-PL';
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.append(u); return s; };
  const page = () => document.body.dataset.page;
  const host = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; } };
  let state = null, lastPage = '';

  /* =================== notes =================== */
  const notes = { list: [], open: null, timer: 0, dirty: false, query: '', confirm: 0 };
  const noteTitle = n => (n.title || '').trim() || (n.text || '').split('\n').map(l => l.trim()).find(Boolean) || t('Bez tytułu');
  const notePreview = n => { const lines = (n.text || '').split('\n').map(l => l.trim()).filter(Boolean); if (!(n.title || '').trim()) lines.shift(); return lines.join(' · '); };
  const when = ms => { const d = new Date(ms), now = new Date(); return d.toDateString() === now.toDateString() ? d.toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' }) : d.toLocaleDateString(locale(), { day: 'numeric', month: 'short', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' }); };
  const sorted = list => [...list].sort((a, b) => (b.pinned === true) - (a.pinned === true) || (b.updated || 0) - (a.updated || 0));
  let notesSig = '';
  function renderNotes() {
    const box = $('#notes-list');
    if (!box) return;
    const q = notes.query.toLowerCase();
    const shown = sorted(notes.list).filter(n => !q || `${n.title || ''} ${n.text || ''} ${n.page?.url || ''}`.toLowerCase().includes(q));
    const sig = JSON.stringify([shown, q, locale()]);
    $('#notes-count').textContent = notes.list.length ? String(notes.list.length) : '';
    $('#notes-empty').hidden = notes.list.length > 0;
    $('#notes-nothing').hidden = !notes.list.length || shown.length > 0;
    if (sig === notesSig) return;
    notesSig = sig;
    box.replaceChildren();
    for (const n of shown) {
      const card = el('article', 'n19-card' + (n.pinned ? ' pinned' : ''));
      card.tabIndex = 0; card.setAttribute('role', 'listitem'); card.dataset.noteId = n.id;
      const top = el('div', 'n19-card-top');
      if (n.pinned) top.append(glyph('pin'));
      const title = el('b', '', noteTitle(n)); title.setAttribute('data-user-content', '');
      top.append(title, el('time', '', when(n.updated || n.created || Date.now())));
      card.append(top);
      const preview = notePreview(n);
      if (preview) { const p = el('p', '', preview); p.setAttribute('data-user-content', ''); card.append(p); }
      if (n.page?.url) {
        const foot = el('div', 'n19-card-page');
        const icon = el('span', 'n19-favicon'); window.OrbitFavicon?.set(icon, n.page.url);
        const name = el('span', '', host(n.page.url)); name.setAttribute('translate', 'no');
        foot.append(icon, name); card.append(foot);
      }
      const open = () => openNote(n.id);
      card.addEventListener('click', open);
      card.addEventListener('keydown', e => { if (e.key === 'Enter') open(); });
      box.append(card);
    }
  }
  function linkRow(n) {
    const row = $('#note-link-row');
    row.hidden = !n?.page?.url;
    $('#note-attach').hidden = Boolean(n?.page?.url);
    if (n?.page?.url) {
      const a = $('#note-link'); a.textContent = n.page.title || host(n.page.url); a.title = n.page.url;
      window.OrbitFavicon?.set($('#note-link-icon'), n.page.url);
    }
    const pin = $('#note-pin'); pin.classList.toggle('active', n?.pinned === true);
    pin.title = t(n?.pinned ? 'Odepnij' : 'Przypnij na górze');
  }
  function words() { const n = $('#note-body').value.trim(); $('#note-words').textContent = `${t('Znaki')}: ${n.length.toLocaleString(locale())}`; }
  function status(text) { $('#note-status').textContent = text; }
  function openNote(id) {
    const n = notes.list.find(x => x.id === id);
    if (!n) return;
    notes.open = id; notes.dirty = false; notes.confirm = 0;
    $('#notes-browse').hidden = true; $('#notes-editor').hidden = false;
    $('#note-title').value = n.title || '';
    $('#note-body').value = n.text || '';
    linkRow(n); words(); status(t('Zapisano'));
    (n.title || n.text ? $('#note-body') : $('#note-title')).focus();
    if (n.title || n.text) { const b = $('#note-body'); b.selectionStart = b.selectionEnd = b.value.length; }
    resetDelete();
  }
  function payload(extra) { return { id: notes.open, title: $('#note-title').value, text: $('#note-body').value, ...extra }; }
  function saveNow(extra) {
    clearTimeout(notes.timer);
    if (!notes.open) return Promise.resolve();
    notes.dirty = false;
    return act('notes-save', payload(extra)).then(() => { if (!notes.dirty) status(t('Zapisano')); }).catch(() => status(t('Nie zapisano')));
  }
  function edited() { notes.dirty = true; status(t('Zapisywanie…')); words(); clearTimeout(notes.timer); notes.timer = setTimeout(() => saveNow(), 450); }
  function closeEditor() {
    if (!notes.open) return;
    const id = notes.open, empty = !$('#note-title').value.trim() && !$('#note-body').value.trim();
    const n = notes.list.find(x => x.id === id);
    const done = empty && !n?.page?.url ? (clearTimeout(notes.timer), act('notes-delete', id)) : saveNow();
    notes.open = null;
    $('#notes-editor').hidden = true; $('#notes-browse').hidden = false;
    notesSig = '';
    return done;
  }
  function createNote(withPage) {
    act('notes-save', { title: '', text: '', withPage }).then(s => { const list = s?.x18?.notes || []; notes.list = list; const newest = [...list].sort((a, b) => (b.created || 0) - (a.created || 0))[0]; if (newest) openNote(newest.id); });
  }
  function resetDelete() { notes.confirm = 0; const d = $('#note-delete'); if (d) { d.classList.remove('danger'); d.title = t('Usuń notatkę'); d.querySelector('use')?.setAttribute('href', '#i-trash'); } }
  if ($('#notes-editor')) {
    $('#notes-new').addEventListener('click', () => createNote(false));
    $('#notes-page').addEventListener('click', () => createNote(true));
    $('#notes-search').addEventListener('input', e => { notes.query = e.target.value.trim(); renderNotes(); });
    $('#note-title').addEventListener('input', edited);
    $('#note-body').addEventListener('input', edited);
    $('#note-title').addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); $('#note-body').focus(); } });
    $('#note-back').addEventListener('click', closeEditor);
    $('#note-pin').addEventListener('click', () => { if (notes.open) saveNow().then(() => act('notes-pin', notes.open)); });
    $('#note-copy').addEventListener('click', () => { const title = $('#note-title').value.trim(), body = $('#note-body').value; navigator.clipboard?.writeText(title ? `${title}\n\n${body}` : body).then(() => status(t('Skopiowano'))).catch(() => {}); });
    $('#note-delete').addEventListener('click', () => {
      const d = $('#note-delete');
      if (Date.now() - notes.confirm < 3500) { const id = notes.open; clearTimeout(notes.timer); notes.open = null; act('notes-delete', id); $('#notes-editor').hidden = true; $('#notes-browse').hidden = false; notesSig = ''; resetDelete(); return; }
      notes.confirm = Date.now(); d.classList.add('danger'); d.title = t('Kliknij ponownie, aby usunąć'); d.querySelector('use')?.setAttribute('href', '#i-check'); status(t('Kliknij ponownie, aby usunąć'));
      setTimeout(() => { if (Date.now() - notes.confirm >= 3400) resetDelete(); }, 3600);
    });
    $('#note-attach').addEventListener('click', () => saveNow({ withPage: true }));
    $('#note-unlink').addEventListener('click', () => saveNow({ unlink: true }));
    $('#note-link').addEventListener('click', e => { e.preventDefault(); const n = notes.list.find(x => x.id === notes.open); if (n?.page?.url) act('navigate', n.page.url); });
    addEventListener('pagehide', () => { if (notes.dirty) saveNow(); });
    document.addEventListener('visibilitychange', () => { if (document.hidden && notes.dirty) saveNow(); });
    document.addEventListener('keydown', e => { if (page() === 'notes' && notes.open && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeEditor(); } }, true);
  }
  function notesState(list) {
    notes.list = Array.isArray(list) ? list : [];
    if (notes.open) {
      const n = notes.list.find(x => x.id === notes.open);
      if (!n) { notes.open = null; $('#notes-editor').hidden = true; $('#notes-browse').hidden = false; }
      else linkRow(n);
    }
    renderNotes();
  }

  /* =================== tab search =================== */
  const ts = { sel: 0, items: [] };
  function mark(text, words) {
    const span = el('span');
    if (!words.length) { span.textContent = text; return span; }
    const lower = text.toLowerCase(); let i = 0;
    const ranges = [];
    for (const w of words) { const at = lower.indexOf(w); if (at >= 0) ranges.push([at, at + w.length]); }
    ranges.sort((a, b) => a[0] - b[0]);
    for (const [a, b] of ranges) { if (a < i) continue; span.append(text.slice(i, a)); span.append(el('mark', '', text.slice(a, b))); i = b; }
    span.append(text.slice(i));
    return span;
  }
  function renderTabs() {
    const list = $('#ts19-list');
    if (!list || !state) return;
    const words = $('#ts19-input').value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const playing = state.x18?.media?.playing ? state.x18.media.id : null;
    ts.items = state.tabs.filter(tab => words.every(w => `${tab.title} ${tab.url}`.toLowerCase().includes(w)));
    ts.sel = Math.min(Math.max(0, ts.sel), Math.max(0, ts.items.length - 1));
    $('#ts19-count').textContent = `${t('Otwarte karty')}: ${state.tabs.length}`;
    $('#ts19-empty').hidden = ts.items.length > 0;
    list.replaceChildren();
    ts.items.forEach((tab, i) => {
      const row = el('div', 'ts19-row' + (i === ts.sel ? ' selected' : '') + (tab.id === state.activeId ? ' current' : ''));
      row.setAttribute('role', 'option'); row.setAttribute('aria-selected', String(i === ts.sel));
      const icon = el('span', 'ts19-icon'); window.OrbitFavicon?.set(icon, tab.url, tab.favicon);
      const text = el('span', 'ts19-text');
      const title = mark(tab.title || tab.url, words); title.className = 'ts19-title'; title.setAttribute('translate', 'no');
      const url = mark(tab.url.replace(/^https?:\/\/(www\.)?/, ''), words); url.className = 'ts19-url'; url.setAttribute('translate', 'no');
      text.append(title, url);
      const badges = el('span', 'ts19-badges');
      const badge = (icon, label) => { const b = el('span', 'ts19-badge'); b.title = t(label); b.append(glyph(icon)); badges.append(b); };
      if (tab.id === playing) badge('volume', 'Odtwarza dźwięk');
      if (tab.muted) badge('mute', 'Wyciszona');
      if (tab.pinned) badge('pin', 'Przypięta');
      if (tab.frozen) badge('moon', 'Zamrożona');
      else if (tab.discarded || tab.sleeping) badge('moon', 'Uśpiona');
      if (tab.id === state.activeId) badges.append(el('span', 'ts19-now', t('Bieżąca')));
      const close = el('button', 'ts19-close'); close.title = t('Zamknij kartę'); close.setAttribute('aria-label', t('Zamknij kartę')); close.append(glyph('close'));
      close.addEventListener('click', e => { e.stopPropagation(); act('close-tab', tab.id); });
      row.append(icon, text, badges, close);
      row.addEventListener('click', () => act('tab-search-pick', tab.id));
      row.addEventListener('mousemove', () => { if (ts.sel !== i) { ts.sel = i; list.querySelectorAll('.ts19-row').forEach((r, k) => r.classList.toggle('selected', k === i)); } });
      list.append(row);
    });
    list.querySelector('.selected')?.scrollIntoView({ block: 'nearest' });
  }
  if ($('#ts19-input')) {
    const input = $('#ts19-input');
    input.addEventListener('input', () => { ts.sel = 0; renderTabs(); });
    input.addEventListener('keydown', e => {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); ts.sel = (ts.sel + (e.key === 'ArrowDown' ? 1 : -1) + ts.items.length) % Math.max(1, ts.items.length); renderTabs(); }
      else if (e.key === 'Enter') { e.preventDefault(); const tab = ts.items[ts.sel]; if (tab) act('tab-search-pick', tab.id); }
      else if (e.key === 'Delete' && (e.shiftKey || !input.value)) { e.preventDefault(); const tab = ts.items[ts.sel]; if (tab) act('close-tab', tab.id); }
      else if (e.key === 'Escape') { e.preventDefault(); act('app-close'); }
    });
  }

  /* =================== creator tools =================== */
  const toHsl = hex => { let r = parseInt(hex.slice(1, 3), 16) / 255, g = parseInt(hex.slice(3, 5), 16) / 255, b = parseInt(hex.slice(5, 7), 16) / 255; const max = Math.max(r, g, b), min = Math.min(r, g, b), l = (max + min) / 2; let h = 0, s = 0; if (max !== min) { const d = max - min; s = l > .5 ? d / (2 - max - min) : d / (max + min); h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4; h *= 60; } return `hsl(${Math.round(h)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)`; };
  const toRgb = hex => `rgb(${parseInt(hex.slice(1, 3), 16)}, ${parseInt(hex.slice(3, 5), 16)}, ${parseInt(hex.slice(5, 7), 16)})`;
  function showColor(hex) {
    const box = $('#dk19-color'); if (!box) return;
    box.hidden = false; $('#dk19-swatch').style.background = hex;
    const values = { hex: hex.toUpperCase(), rgb: toRgb(hex), hsl: toHsl(hex) };
    box.querySelectorAll('[data-copy]').forEach(b => { const v = values[b.dataset.copy]; b.textContent = v; b.onclick = () => navigator.clipboard?.writeText(v).then(() => { b.classList.add('copied'); setTimeout(() => b.classList.remove('copied'), 900); }); });
  }
  let colorsSig = '';
  function renderColors(colors) {
    const box = $('#dk19-colors'); if (!box) return;
    const sig = JSON.stringify(colors); if (sig === colorsSig) return; colorsSig = sig;
    box.replaceChildren();
    $('#dk19-colors-empty').hidden = colors.length > 0; $('#dk19-clear').hidden = !colors.length;
    for (const c of colors) { const b = el('button', 'dk19-dot'); b.style.background = c; b.title = c.toUpperCase(); b.setAttribute('aria-label', c); b.addEventListener('click', () => { showColor(c); navigator.clipboard?.writeText(c.toUpperCase()).catch(() => {}); }); box.append(b); }
  }
  if ($('#dk19-pick')) {
    $('#dk19-pick').addEventListener('click', async () => {
      if (!window.EyeDropper) { $('#dk19-pick small').textContent = t('Pipeta nie jest dostępna w tej wersji WebView2.'); return; }
      try { const r = await new EyeDropper().open(); const hex = r.sRGBHex.toLowerCase(); showColor(hex); act('devkit-color', hex); navigator.clipboard?.writeText(hex.toUpperCase()).catch(() => {}); } catch {}
    });
    $('#dk19-ruler').addEventListener('click', () => act('devkit-mode', 'ruler'));
    $('#dk19-fonts').addEventListener('click', () => act('devkit-mode', 'fonts'));
    $('#dk19-hide').addEventListener('click', () => act('hide-element'));
    $('#dk19-clear').addEventListener('click', () => act('devkit-colors-clear'));
  }

  /* =================== page source =================== */
  let sourceSig = '', sourceText = '';
  function highlight(text) {
    const frag = document.createDocumentFragment();
    const re = /(<!--[\s\S]*?-->)|(<!DOCTYPE[^>]*>)|(<\/?)([\w:-]+)|(\s)([\w:@.-]+)(=)("[^"]*"|'[^']*'|[^\s>]+)?|(\/?>)/gi;
    let last = 0, inTag = false, m;
    const push = (cls, s) => { if (!s) return; if (!cls) { frag.append(s); return; } frag.append(el('span', cls, s)); };
    while ((m = re.exec(text))) {
      if (!inTag && (m[5] || m[9])) { continue; }
      push('', text.slice(last, m.index));
      if (m[1]) push('c', m[1]);
      else if (m[2]) push('d', m[2]);
      else if (m[3]) { push('p', m[3]); push('t', m[4]); inTag = true; }
      else if (m[5]) { push('', m[5]); push('a', m[6]); if (m[7]) push('p', m[7]); if (m[8]) push('s', m[8]); }
      else if (m[9]) { push('p', m[9]); inTag = false; }
      last = re.lastIndex;
    }
    push('', text.slice(last));
    return frag;
  }
  function renderSource(src) {
    if (!src || !$('#src19-pre')) return;
    const sig = JSON.stringify([src.url, src.text?.length, src.title]); if (sig === sourceSig) return; sourceSig = sig;
    sourceText = src.text || '';
    $('#src19-url').textContent = src.url || '';
    const pre = $('#src19-pre'); pre.replaceChildren();
    const big = sourceText.length > 600000;
    $('#src19-note').hidden = !(big || src.truncated);
    $('#src19-note').textContent = t(src.truncated ? 'Plik jest bardzo duży – pokazano tylko jego początek.' : 'Duży plik – kolorowanie składni jest wyłączone.');
    const lines = sourceText.split('\n').length;
    pre.style.setProperty('--gutter', String(lines).length + 1 + 'ch');
    if (big) pre.textContent = sourceText; else pre.append(highlight(sourceText));
    $('.src19-code').scrollTop = 0;
  }
  if ($('#src19-wrap')) {
    let wrap = false;
    try { wrap = localStorage.getItem('orbit-source-wrap') === '1'; } catch {}
    const apply = () => { $('.src19-code').classList.toggle('wrap', wrap); $('#src19-wrap').classList.toggle('active', wrap); };
    apply();
    $('#src19-wrap').addEventListener('click', () => { wrap = !wrap; try { localStorage.setItem('orbit-source-wrap', wrap ? '1' : '0'); } catch {} apply(); });
    $('#src19-copy').addEventListener('click', () => navigator.clipboard?.writeText(sourceText).then(() => { const b = $('#src19-copy'); b.lastChild.textContent = t('Skopiowano'); setTimeout(() => { b.lastChild.textContent = t('Kopiuj'); }, 1200); }).catch(() => {}));
  }

  /* =================== address menu =================== */
  const menu = $('#page-address-menu .am19');
  if (menu) {
    menu.querySelectorAll('button').forEach(b => b.addEventListener('click', () => act('address-command', b.dataset.cmd)));
    menu.addEventListener('keydown', e => {
      const items = [...menu.querySelectorAll('button')], i = items.indexOf(document.activeElement);
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); items[(i + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length].focus(); }
      else if (e.key === 'Escape') act('address-command', 'focus');
    });
  }

  /* =================== menu rows, site info, translate =================== */
  function installMenu() {
    const box = $('#browser-menu');
    if (!box || box.querySelector('[data-orbit19]')) return;
    const row = (label, action, icon, key) => {
      const b = el('button', 'menu-row'); b.dataset.orbit19 = action;
      b.append(glyph(icon), document.createTextNode(label));
      if (key) b.append(el('kbd', '', key));
      b.addEventListener('click', () => act(action));
      return b;
    };
    const rows = [row('Szukaj w kartach', 'tab-search', 'tabs', 'Ctrl+Shift+A'), row('Narzędzia twórcy', 'devkit', 'pipette', ''), row('Ukryj element na stronie', 'hide-element', 'eye-off', ''), row('Źródło strony', 'view-source', 'code', 'Ctrl+U'), row('Zapisz stronę jako…', 'save-page', 'download', 'Ctrl+S')];
    const anchor = box.querySelector('[data-orbit17="copy-url"]') || box.querySelector('[data-orbit17]');
    if (anchor) anchor.after(...rows); else box.append(...rows);
    window.OrbitI18n?.refresh(box);
  }
  installMenu();
  const menuBox = $('#browser-menu'); if (menuBox) new MutationObserver(installMenu).observe(menuBox, { childList: true });

  function siteInfo(s) {
    const actions = $('#page-site-info .x18-site-actions');
    if (!actions) return;
    let row = $('#x19-hidden-row');
    if (!row) {
      row = el('div', 'x19-hidden-row'); row.id = 'x19-hidden-row';
      const text = el('span'); text.id = 'x19-hidden-text';
      const hide = el('button', 'button secondary'); hide.id = 'x19-hide'; hide.append(glyph('eye-off'), document.createTextNode(t('Ukryj element')));
      hide.addEventListener('click', () => act('hide-element'));
      const restore = el('button', 'button secondary'); restore.id = 'x19-restore'; restore.textContent = t('Przywróć');
      restore.addEventListener('click', () => act('hidden-clear'));
      row.append(text, hide, restore); actions.append(row);
    }
    const n = s.x19?.hiddenCount || 0;
    $('#x19-hidden-text').textContent = n ? `${t('Ukryte elementy')}: ${n}` : t('Brak ukrytych elementów');
    $('#x19-restore').hidden = !n;
  }
  function translateToggle(s) {
    const pageBox = $('#page-translate');
    if (!pageBox || !pageBox.childElementCount) return;
    let row = $('#x19-translate-row');
    if (!row) {
      row = el('label', 'x19-switch-row'); row.id = 'x19-translate-row';
      const box = el('input'); box.type = 'checkbox'; box.id = 'x19-translate-selection';
      box.addEventListener('change', () => act('translate-selection', box.checked));
      row.append(box, el('span', '', t('Pokazuj przycisk tłumaczenia po zaznaczeniu tekstu')));
      pageBox.append(row);
    }
    $('#x19-translate-selection').checked = s.x19?.translateSelection !== false;
  }

  function render(s) {
    if (!s) return;
    state = s;
    const p = page();
    if (p !== lastPage) opened(p);
    if (p === 'notes') notesState(s.x18?.notes);
    else if (p === 'tab-search') renderTabs();
    else if (p === 'devkit') renderColors(s.x19?.colors || []);
    else if (p === 'source') renderSource(s.x19?.source);
    else if (p === 'site-info') siteInfo(s);
    else if (p === 'translate') translateToggle(s);
  }
  function opened(p) {
    if (lastPage === 'notes' && p !== 'notes' && notes.open) closeEditor();
    lastPage = p;
    if (p === 'tab-search') { const i = $('#ts19-input'); i.value = ''; ts.sel = 0; renderTabs(); setTimeout(() => i.focus(), 0); }
    else if (p === 'address-menu') setTimeout(() => $('#page-address-menu button')?.focus(), 0);
  }
  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { const r = route(...args); opened(args[0]); if (args[3]) render(args[3]); return r; };
  api.onState(render);
  opened(page());
})();
