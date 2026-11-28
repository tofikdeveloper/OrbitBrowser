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
  const btn = (cls, label, onclick, icon) => { const b = el('button', cls); b.type = 'button'; if (icon) b.append(glyph(icon)); if (label) b.append(document.createTextNode(label)); if (onclick) b.addEventListener('click', onclick); return b; };
  const page = () => document.body.dataset.page;
  const host = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; } };
  const mib = n => n >= 1024 ? (n / 1024).toFixed(n >= 10240 ? 0 : 1) + ' GiB' : Math.round(n) + ' MiB';
  const favicon = url => { const s = el('span', 'f20-favicon'); window.OrbitFavicon?.set(s, url); return s; };
  const minutes = secs => { if (secs > 0 && secs < 60) return '<1 min'; const m = Math.round(secs / 60); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`; };
  let state = null, lastPage = '';

  /* =================== custom look inside panels =================== */
  function applyLook(look) {
    const root = document.documentElement, on = Boolean(look?.enabled);
    root.toggleAttribute('data-look', on);
    if (on) { root.style.setProperty('--look-accent', look.accent); root.style.setProperty('--look-radius', look.radius + 'px'); root.dataset.lookFont = look.font; }
    else { root.style.removeProperty('--look-accent'); root.style.removeProperty('--look-radius'); delete root.dataset.lookFont; }
  }

  /* =================== Orbit Control =================== */
  let controlBuilt = false;
  function buildControl() {
    const pageEl = $('#page-control');
    if (!pageEl || controlBuilt) return;
    controlBuilt = true;
    pageEl.classList.add('c20-page');
    const box = el('section', 'c20'); box.id = 'c20';
    box.innerHTML = `
      <div class="c20-hero">
        <div class="c20-ram">
          <span class="c20-kicker">${t('Pamięć używana przez Orbit')}</span>
          <div class="c20-total"><b id="c20-total">—</b><small id="c20-unit">MiB</small></div>
          <div class="c20-bar" aria-hidden="true"><i class="pages"></i><i class="engine"></i><i class="orbit"></i></div>
          <div class="c20-legend"><span class="pages">${t('Strony')} <b id="c20-pages">—</b></span><span class="engine">${t('Silnik')} <b id="c20-engine">—</b></span><span class="orbit">${t('Interfejs')} <b id="c20-orbit">—</b></span></div>
        </div>
        <div class="c20-release">
          <button class="button primary c20-release-btn" id="c20-release"></button>
          <p id="c20-released" role="status"></p>
        </div>
      </div>
      <div class="c20-grid">
        <article class="c20-card">
          <header><span class="c20-ico">${'<svg><use href="#i-moon"/></svg>'}</span><div><h3>${t('Usypianie kart w tle')}</h3><p>${t('Nieużywane karty są zwalniane z pamięci. Wracają po kliknięciu.')}</p></div></header>
          <label class="c20-select"><span>${t('Po czasie')}</span><select id="c20-auto"><option value="0">${t('Nigdy')}</option><option value="5">5 min</option><option value="10">10 min</option><option value="15">15 min</option><option value="30">30 min</option><option value="60">60 min</option></select></label>
        </article>
        <article class="c20-card">
          <header><span class="c20-ico"><svg><use href="#i-ram"/></svg></span><div><h3>${t('Limit pamięci')}</h3><p>${t('Po przekroczeniu Orbit zwalnia najdawniej używane karty.')}</p></div><button class="switch" role="switch" id="c20-soft" aria-label="${t('Limit pamięci')}"><span></span></button></header>
          <div class="c20-range"><input type="range" id="c20-soft-mib" min="1024" max="8192" step="256" aria-label="${t('Limit pamięci')}"><output id="c20-soft-out"></output></div>
        </article>
        <article class="c20-card">
          <header><span class="c20-ico"><svg><use href="#i-shield"/></svg></span><div><h3>${t('Twardy limit Windows')}</h3><p id="c20-hard-text"></p></div><button class="switch" role="switch" id="c20-hard" aria-label="${t('Twardy limit Windows')}"><span></span></button></header>
        </article>
      </div>
      <div class="c20-tabs-head"><h2>${t('Karty')} <span id="c20-tab-count"></span></h2><button class="button secondary" id="c20-sleep-all"></button></div>
      <div id="c20-tabs" class="c20-tabs" role="list"></div>
      <p class="c20-note">${t('Zamrożenie zapisuje obraz strony i zwalnia całą pamięć karty. Po kliknięciu strona wczytuje się ponownie.')}</p>
      <details class="c20-advanced" id="c20-advanced"><summary>${t('Zaawansowane: limit procesora')}</summary></details>`;
    const heading = pageEl.querySelector('.page-heading');
    (heading || pageEl.firstElementChild).after(box);
    const grid = pageEl.querySelector('.resource-grid');
    const cpu = pageEl.querySelector('.cpu-card');
    if (cpu) $('#c20-advanced').append(cpu);
    if (grid) grid.hidden = true;
    pageEl.querySelector('.control-method')?.setAttribute('hidden', '');
    $('#control-tabs')?.closest('.control-section')?.setAttribute('hidden', '');
    const lead = heading?.querySelector('.page-lead'); if (lead) lead.textContent = t('Pamięć, karty i wydajność w jednym miejscu.');
    $('#c20-release').append(glyph('ram'), el('span', '', t('Zwolnij pamięć')));
    $('#c20-sleep-all').append(glyph('moon'), document.createTextNode(t('Uśpij karty w tle')));
    $('#c20-release').addEventListener('click', () => act('memory-release'));
    $('#c20-sleep-all').addEventListener('click', () => act('sleep-background'));
    $('#c20-auto').addEventListener('change', e => act('memory-settings', { autoMinutes: Number(e.target.value) }));
    $('#c20-soft').addEventListener('click', e => act('memory-settings', { softLimit: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
    $('#c20-hard').addEventListener('click', e => act('memory-settings', { hardLimit: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
    const range = $('#c20-soft-mib');
    range.addEventListener('input', () => { $('#c20-soft-out').textContent = mib(Number(range.value)); });
    range.addEventListener('change', () => act('memory-settings', { softMiB: Number(range.value) }));
  }
  let tabsSig = '';
  function renderControl(s) {
    buildControl();
    const m = s.x20?.memory || {};
    const sample = s.resources?.sample || {};
    const total = sample.privateMiB || 0;
    $('#c20-total').textContent = total ? (total >= 1024 ? (total / 1024).toFixed(2) : Math.round(total)) : '—';
    $('#c20-unit').textContent = total >= 1024 ? 'GiB' : 'MiB';
    const g = m.groups || {};
    const sum = (g.pages || 0) + (g.engine || 0) + (g.orbit || 0) || 1;
    for (const k of ['pages', 'engine', 'orbit']) {
      $('#c20-' + k).textContent = g[k] !== undefined ? mib(g[k]) : '—';
      const bar = document.querySelector('.c20-bar .' + k); if (bar) bar.style.flexGrow = String(Math.max(0.02, (g[k] || 0) / sum));
    }
    const rel = $('#c20-release');
    rel.disabled = Boolean(m.releasing);
    rel.querySelector('span').textContent = m.releasing ? t('Zwalnianie…') : t('Zwolnij pamięć');
    const freed = m.released;
    $('#c20-released').textContent = freed && Date.now() - freed.at < 60000 ? (freed.freed > 0 ? `${t('Odzyskano')} ${mib(freed.freed)}` : t('Nie było czego zwolnić. Wszystkie karty są w użyciu lub chronione.')) : t('Zwalnia karty w tle i oddaje pamięć systemowi.');
    const auto = $('#c20-auto'); if (document.activeElement !== auto) auto.value = String(m.autoMinutes ?? 15);
    $('#c20-soft').setAttribute('aria-checked', String(Boolean(m.softLimit)));
    const range = $('#c20-soft-mib');
    if (document.activeElement !== range) { range.value = String(m.softMiB || 2048); $('#c20-soft-out').textContent = mib(m.softMiB || 2048); }
    range.disabled = !m.softLimit;
    $('#c20-hard').setAttribute('aria-checked', String(Boolean(m.hardLimit)));
    $('#c20-hard-text').textContent = `${t('Bezpiecznik: Windows nie przydzieli więcej niż')} ${mib((m.softMiB || 2048) + 1024)}. ${t('Strona, która go przekroczy, może się zawiesić.')}`;
    const tabs = s.tabs || [];
    const heap = m.tabs || {}, heapSum = Object.values(heap).reduce((a, b) => a + b + 8, 0) || 1;
    const mem = Object.fromEntries(Object.entries(heap).map(([k, v]) => [k, (g.pages || 0) * (v + 8) / heapSum]));
    const list = [...tabs].sort((a, b) => (mem[b.id] || 0) - (mem[a.id] || 0));
    const sig = JSON.stringify([list.map(x => [x.id, x.title, x.url, x.frozen, x.discarded, x.sleeping, x.protected, x.pinned, mem[x.id]]), s.activeId, locale()]);
    $('#c20-tab-count').textContent = String(tabs.length);
    if (sig === tabsSig) return;
    tabsSig = sig;
    const max = Math.max(1, ...Object.values(mem));
    const box = $('#c20-tabs'); box.replaceChildren();
    for (const tab of list) {
      const row = el('div', 'c20-tab'); row.setAttribute('role', 'listitem');
      const status = tab.frozen ? ['frozen', t('Zamrożona')] : tab.discarded ? ['off', t('Zwolniona')] : tab.sleeping ? ['sleep', t('Uśpiona')] : tab.id === s.activeId ? ['active', t('Bieżąca')] : ['bg', t('W tle')];
      const main = el('button', 'c20-tab-main'); main.type = 'button';
      main.addEventListener('click', () => act('select-tab', tab.id));
      const text = el('span', 'c20-tab-text');
      const title = el('b', '', tab.title || host(tab.url) || t('Nowa karta')); title.setAttribute('data-user-content', '');
      const sub = el('small', '', host(tab.url)); sub.setAttribute('translate', 'no');
      text.append(title, sub);
      main.append(favicon(tab.url), text);
      const memBox = el('span', 'c20-tab-mem');
      const live = mem[tab.id];
      memBox.append(el('span', 'c20-mem-value', live ? '~' + mib(live) : '—')); memBox.title = t('Szacunkowy udział karty w pamięci stron');
      const meter = el('i', 'c20-meter'); const fill = el('i'); fill.style.width = live ? Math.max(4, live / max * 100) + '%' : '0'; meter.append(fill); memBox.append(meter);
      const chip = el('span', 'c20-status ' + status[0], status[1]);
      const actions = el('span', 'c20-tab-actions');
      if (tab.frozen) actions.append(btn('c20-act', t('Przywróć'), () => act('thaw-tab', tab.id), 'reload'));
      else if (!tab.url.startsWith('orbit:')) {
        const fz = btn('c20-act icon', '', () => act('freeze-tab-force', tab.id), 'snow'); fz.title = t('Zamroź teraz'); fz.setAttribute('aria-label', fz.title);
        actions.append(fz);
        if (tab.id !== s.activeId && !tab.discarded) { const off = btn('c20-act icon', '', () => act('tab-discard', tab.id), 'power'); off.title = t('Zwolnij z pamięci'); off.setAttribute('aria-label', off.title); actions.append(off); }
        const pr = btn('c20-act icon' + (tab.protected ? ' on' : ''), '', () => act('tab-protect', tab.id), 'shield'); pr.title = tab.protected ? t('Chroniona przed zwalnianiem') : t('Chroń przed zwalnianiem'); pr.setAttribute('aria-label', pr.title); pr.setAttribute('aria-pressed', String(Boolean(tab.protected)));
        actions.append(pr);
      }
      const close = btn('c20-act icon', '', () => act('close-tab', tab.id), 'close'); close.title = t('Zamknij kartę'); close.setAttribute('aria-label', close.title);
      actions.append(close);
      row.append(main, memBox, chip, actions);
      box.append(row);
    }
  }

  /* =================== Import =================== */
  const COLORS = { Chrome: '#4285f4', Edge: '#0f8be0', Brave: '#fb542b', Firefox: '#ff7139', Opera: '#ff1b2d', 'Opera GX': '#fa1e4e', Vivaldi: '#ef3939', Chromium: '#4c8bf5', Yandex: '#fc3f1d' };
  const imp = { built: false, step: 'pick', id: '', busy: false, file: false, opts: { bookmarks: true, history: true, sessions: true, shortcuts: true } };
  function buildImport() {
    const pageEl = $('#page-import');
    if (!pageEl || imp.built) return;
    imp.built = true;
    const legacy = el('div', 'i20-legacy'); legacy.hidden = true;
    legacy.append(...pageEl.childNodes);
    const box = el('div', 'i20');
    box.innerHTML = `
      <header class="i20-hero">
        <div class="i20-art" aria-hidden="true"><span class="i20-b a"></span><span class="i20-b b"></span><span class="i20-b c"></span><span class="i20-arrow"><svg><use href="#i-arrow"/></svg></span><span class="i20-orbit"><svg><use href="#i-orbit"/></svg></span></div>
        <h1>${t('Przenieś się do Orbit')}</h1>
        <p>${t('Zakładki, historia, zalogowane sesje i ulubione strony. Oryginalna przeglądarka zostaje nietknięta.')}</p>
      </header>
      <ol class="i20-steps"><li data-step="pick">${t('Źródło')}</li><li data-step="what">${t('Dane')}</li><li data-step="done">${t('Gotowe')}</li></ol>
      <section class="i20-panel" id="i20-pick">
        <h2>${t('Z której przeglądarki?')}</h2>
        <div id="i20-sources" class="i20-sources"></div>
        <p id="i20-none" class="i20-empty" hidden>${t('Nie znaleziono innych przeglądarek na tym komputerze.')}</p>
        <div class="i20-alt"><button class="i20-link" id="i20-file" type="button"><svg><use href="#i-folder"/></svg>${t('Wczytaj zakładki z pliku HTML')}</button><button class="i20-link" id="i20-rescan" type="button"><svg><use href="#i-reload"/></svg>${t('Szukaj ponownie')}</button></div>
      </section>
      <section class="i20-panel" id="i20-what" hidden>
        <div class="i20-source-head"><button class="icon-button" id="i20-back" type="button" aria-label="${t('Wróć')}"><svg><use href="#i-back"/></svg></button><span id="i20-logo" class="i20-logo"></span><div><b id="i20-name"></b><small>${t('Wybierz, co chcesz przenieść')}</small></div></div>
        <div class="i20-options" id="i20-options"></div>
        <p class="i20-hint" id="i20-hint"></p>
        <button class="button primary i20-go" id="i20-go" type="button"></button>
      </section>
      <section class="i20-panel i20-busy" id="i20-busy" hidden><span class="i20-spinner"></span><b id="i20-busy-text"></b><small>${t('Jeśli przeglądarka źródłowa jest otwarta, Orbit czyta kopię jej danych.')}</small></section>
      <section class="i20-panel i20-done" id="i20-done" hidden>
        <span class="i20-check"><svg><use href="#i-check"/></svg></span>
        <h2>${t('Gotowe. Witaj w Orbit!')}</h2>
        <div class="i20-summary" id="i20-summary"></div>
        <p class="i20-hint" id="i20-done-note"></p>
        <div class="i20-done-actions"><button class="button primary" id="i20-newtab" type="button">${t('Zacznij przeglądać')}</button><button class="button secondary" id="i20-bookmarks" type="button">${t('Pokaż zakładki')}</button><button class="i20-link" id="i20-again" type="button">${t('Importuj z innej przeglądarki')}</button></div>
      </section>
      <p class="i20-error" id="i20-error" role="alert" hidden></p>
      <p class="i20-foot">${t('Dane są przenoszone lokalnie, bez wysyłania do internetu. Hasła nie są importowane.')}</p>`;
    pageEl.append(box, legacy);
    $('#i20-file').addEventListener('click', async () => { imp.file = true; imp.id = ''; await act('import-file'); });
    $('#i20-rescan').addEventListener('click', () => act('import-sources'));
    $('#i20-back').addEventListener('click', () => { imp.step = 'pick'; imp.file = false; renderImport(state); });
    $('#i20-go').addEventListener('click', runImport);
    $('#i20-again').addEventListener('click', () => { imp.step = 'pick'; imp.file = false; renderImport(state); });
    $('#i20-newtab').addEventListener('click', () => act('navigate', 'orbit://newtab'));
    $('#i20-bookmarks').addEventListener('click', () => act('navigate', 'orbit://bookmarks'));
  }
  async function scan(id) {
    imp.id = id; imp.file = false; imp.busy = 'scan'; renderImport(state);
    try { await act('import-scan', id); } finally { imp.busy = false; }
    const sc = state?.import?.scan;
    if (sc && sc.id === id) {
      imp.step = 'what';
      imp.opts = { bookmarks: sc.bookmarks > 0, history: sc.history > 0, sessions: sc.sessions > 0, shortcuts: (sc.shortcuts || []).length > 0 };
    }
    renderImport(state);
  }
  async function runImport() {
    imp.busy = 'run'; renderImport(state);
    try {
      if (imp.file) await act('import-commit');
      else await act('import-run', { id: imp.id, ...imp.opts });
    } finally { imp.busy = false; }
    if (state?.import?.result) imp.step = 'done';
    renderImport(state);
  }
  let sourcesSig = '';
  function optionCard(key, icon, title, count, desc, disabled) {
    const card = el('label', 'i20-option' + (disabled ? ' disabled' : ''));
    const box = el('input'); box.type = 'checkbox'; box.checked = !disabled && imp.opts[key]; box.disabled = disabled;
    box.addEventListener('change', () => { imp.opts[key] = box.checked; renderImport(state); });
    const ico = el('span', 'i20-option-ico'); ico.append(glyph(icon));
    const text = el('span', 'i20-option-text');
    text.append(el('b', '', title), el('small', '', desc));
    card.append(box, ico, text, el('span', 'i20-count', count));
    return card;
  }
  function renderImport(s) {
    buildImport();
    if (!s) return;
    const data = s.import || {};
    const sources = data.sources || [];
    const sig = JSON.stringify(sources);
    if (sig !== sourcesSig) {
      sourcesSig = sig;
      const box = $('#i20-sources'); box.replaceChildren();
      for (const src of sources) {
        const card = el('button', 'i20-source'); card.type = 'button';
        const logo = el('span', 'i20-logo', (src.browserName || '?').slice(0, 1)); logo.style.setProperty('--c', COLORS[src.browserName] || '#6b7a99');
        const text = el('span', 'i20-source-text');
        const pn = el('small', '', src.profile || ''); pn.setAttribute('data-user-content', '');
        text.append(el('b', '', src.browserName || src.name), pn);
        card.append(logo, text, glyph('arrow'));
        card.addEventListener('click', () => scan(src.id));
        box.append(card);
      }
      $('#i20-none').hidden = sources.length > 0;
    }
    if (imp.file && data.preview && imp.step === 'pick' && !imp.busy) imp.step = 'what';
    const step = imp.busy ? 'busy' : imp.step;
    $('#i20-pick').hidden = step !== 'pick';
    $('#i20-what').hidden = step !== 'what';
    $('#i20-busy').hidden = step !== 'busy';
    $('#i20-done').hidden = step !== 'done';
    $('#i20-busy-text').textContent = imp.busy === 'scan' ? t('Sprawdzam profil…') : t('Przenoszę dane…');
    const order = ['pick', 'what', 'done'], at = order.indexOf(imp.step);
    document.querySelectorAll('.i20-steps li').forEach((li, i) => { li.classList.toggle('current', i === at); li.classList.toggle('past', i < at); });
    const err = $('#i20-error'); err.hidden = !data.error; err.textContent = data.error || '';
    if (step === 'what') {
      const opts = $('#i20-options'); opts.replaceChildren();
      const num = n => Number(n || 0).toLocaleString(locale());
      if (imp.file) {
        const p = data.preview || {};
        $('#i20-name').textContent = t('Plik zakładek HTML');
        const logo = $('#i20-logo'); logo.textContent = 'H'; logo.style.setProperty('--c', '#6b7a99');
        opts.append(optionCard('bookmarks', 'star', t('Zakładki'), num(p.bookmarks), t('Foldery zostaną zachowane.'), !p.bookmarks));
        $('#i20-hint').textContent = '';
        $('#i20-go').textContent = t('Importuj zakładki');
        $('#i20-go').disabled = !p.bookmarks;
      } else {
        const sc = data.scan || {};
        const src = sources.find(x => x.id === imp.id) || {};
        $('#i20-name').textContent = sc.name || src.name || '';
        const logo = $('#i20-logo'); logo.textContent = (src.browserName || '?').slice(0, 1); logo.style.setProperty('--c', COLORS[src.browserName] || '#6b7a99');
        opts.append(
          optionCard('bookmarks', 'star', t('Zakładki'), num(sc.bookmarks), t('Razem z folderami. Duplikaty są pomijane.'), !sc.bookmarks),
          optionCard('history', 'history', t('Historia przeglądania'), num(sc.history), t('Ostatnie 5000 odwiedzonych stron.'), !sc.history),
          optionCard('sessions', 'lock', t('Zalogowane sesje'), num(sc.sessions), sc.protectedSessions ? `${num(sc.protectedSessions)} ${t('chronionych przez przeglądarkę wymaga ponownego logowania.')}` : t('Pozostaniesz zalogowany na stronach.'), !sc.sessions));
        const sites = sc.shortcuts || [];
        const card = optionCard('shortcuts', 'grid', t('Ulubione strony na nowej karcie'), num(sites.length), t('Najczęściej odwiedzane strony jako skróty.'), !sites.length);
        if (sites.length) {
          const chips = el('span', 'i20-chips');
          for (const site of sites) { const c = el('span', 'i20-chip'); c.append(favicon(site.url), el('span', '', site.title)); c.setAttribute('data-user-content', ''); chips.append(c); }
          card.querySelector('.i20-option-text').append(chips);
        }
        opts.append(card);
        const chosen = ['bookmarks', 'history', 'sessions', 'shortcuts'].filter(k => imp.opts[k]).length;
        const empty = !sc.bookmarks && !sc.history && !sc.sessions && !sites.length;
        $('#i20-hint').textContent = empty
          ? [t('W tym profilu nie ma danych, które można przenieść.'), sc.protectedSessions ? `${num(sc.protectedSessions)} ${t('chronionych przez przeglądarkę wymaga ponownego logowania.')}` : ''].filter(Boolean).join(' ')
          : t('Istniejące dane w Orbit zostaną zachowane.');
        $('#i20-go').textContent = empty ? t('Nic do zaimportowania') : chosen ? t('Importuj wybrane') : t('Wybierz co najmniej jedną pozycję');
        $('#i20-go').disabled = empty || !chosen;
      }
    }
    if (step === 'done' && data.result) {
      const r = data.result, sum = $('#i20-summary'); sum.replaceChildren();
      for (const [icon, n, label] of [['star', r.bookmarks, t('zakładek')], ['history', r.history, t('wpisów historii')], ['lock', r.sessions, t('sesji')], ['grid', r.shortcuts, t('skrótów')]]) {
        if (n === undefined) continue;
        const c = el('div', 'i20-stat'); c.append(glyph(icon), el('b', '', Number(n).toLocaleString(locale())), el('span', '', label)); sum.append(c);
      }
      const prot = Number(data.protectedSessions || 0);
      $('#i20-done-note').textContent = [r.sessionNote, prot ? `${prot.toLocaleString(locale())} ${t('chronionych przez przeglądarkę wymaga ponownego logowania.')}` : ''].filter(Boolean).join(' ');
    }
  }

  /* =================== Settings =================== */
  let settingsBuilt = false;
  const LOOK_ACCENTS = ['#4f7cff', '#7c5cff', '#e0467c', '#f0743e', '#e5a91a', '#2fa36b', '#1aa3b8', '#5b6b85'];
  const LOOK_BASES = ['#20242d', '#f3f4f8', '#e9edf7', '#1c2b3f', '#2b2238', '#21302a', '#3a2a24', '#fdf6ec'];
  let lookDraft = null, lookTimer = 0;
  const sendLook = () => { clearTimeout(lookTimer); lookTimer = setTimeout(() => act('look', lookDraft), 120); };
  function seg(name, options, onpick) {
    const wrap = el('div', 'l20-seg'); wrap.dataset.seg = name; wrap.setAttribute('role', 'radiogroup');
    for (const [value, label] of options) {
      const b = el('button', '', label); b.type = 'button'; b.dataset.value = value; b.setAttribute('role', 'radio');
      b.addEventListener('click', () => onpick(value));
      wrap.append(b);
    }
    return wrap;
  }
  function swatches(name, list, onpick) {
    const wrap = el('div', 'l20-swatches'); wrap.dataset.swatch = name;
    for (const c of list) { const b = el('button'); b.type = 'button'; b.style.background = c; b.dataset.value = c; b.setAttribute('aria-label', c); b.addEventListener('click', () => onpick(c)); wrap.append(b); }
    const pick = el('input'); pick.type = 'color'; pick.setAttribute('aria-label', t('Własny kolor'));
    pick.addEventListener('input', () => onpick(pick.value));
    wrap.append(pick);
    return wrap;
  }
  function lookEditor() {
    const card = el('div', 'settings-card l20'); card.id = 'look20';
    const set = (k, v) => { lookDraft = { ...(lookDraft || state?.x20?.look || {}), [k]: v, enabled: k === 'enabled' ? v : true }; renderLook(lookDraft); sendLook(); };
    card.innerHTML = `<div class="setting-row"><div><h3>${t('Własny wygląd')}</h3><p>${t('Kolory, kształt kart, pasek adresu i czcionka. Zmiany widać od razu.')}</p></div><button class="switch" role="switch" id="l20-enabled" aria-label="${t('Własny wygląd')}"><span></span></button></div>
      <div class="l20-body"><div class="l20-preview" aria-hidden="true"><div class="l20-p-tabs"><i class="on"></i><i></i><i></i></div><div class="l20-p-bar"><span></span><em></em></div><div class="l20-p-page"><b></b><i></i><i></i></div></div><div class="l20-controls" id="l20-controls"></div></div>`;
    const c = card.querySelector('#l20-controls');
    const row = (label, node) => { const r = el('div', 'l20-row'); r.append(el('span', 'l20-label', label), node); c.append(r); };
    row(t('Kolor akcentu'), swatches('accent', LOOK_ACCENTS, v => set('accent', v)));
    row(t('Kolor paska'), swatches('base', LOOK_BASES, v => set('base', v)));
    row(t('Karty'), seg('tabs', [['rounded', t('Zaokrąglone')], ['pill', t('Pigułki')], ['square', t('Proste')], ['underline', t('Podkreślenie')]], v => set('tabs', v)));
    row(t('Pasek adresu'), seg('address', [['soft', t('Miękki')], ['outline', t('Obrys')], ['floating', t('Pływający')]], v => set('address', v)));
    row(t('Czcionka'), seg('font', [['system', t('Systemowa')], ['rounded', t('Nowoczesna')], ['serif', t('Szeryfowa')], ['mono', t('Stała szerokość')]], v => set('font', v)));
    const radius = el('input'); radius.type = 'range'; radius.min = '0'; radius.max = '18'; radius.id = 'l20-radius'; radius.setAttribute('aria-label', t('Zaokrąglenie'));
    radius.addEventListener('input', () => set('radius', Number(radius.value)));
    row(t('Zaokrąglenie'), radius);
    const glass = el('button', 'switch'); glass.setAttribute('role', 'switch'); glass.id = 'l20-glass'; glass.append(el('span')); glass.setAttribute('aria-label', t('Efekt szkła'));
    glass.addEventListener('click', () => set('glass', glass.getAttribute('aria-checked') !== 'true'));
    row(t('Efekt szkła'), glass);
    const reset = btn('text-button l20-reset', t('Przywróć domyślny wygląd'), () => { lookDraft = { enabled: false }; act('look', lookDraft); });
    c.append(reset);
    const kept = el('p', 'l20-kept', t('Wyłączony wygląd zostaje zapisany — włącz go ponownie, aby wrócić do swoich ustawień.'));
    card.querySelector('.setting-row > div')?.append(kept);
    card.querySelector('#l20-enabled').addEventListener('click', e => set('enabled', e.currentTarget.getAttribute('aria-checked') !== 'true'));
    return card;
  }
  function renderLook(look) {
    const card = $('#look20');
    if (!card || !look) return;
    card.querySelector('#l20-enabled').setAttribute('aria-checked', String(Boolean(look.enabled)));
    card.classList.toggle('off', !look.enabled);
    for (const k of ['tabs', 'address', 'font']) card.querySelectorAll(`[data-seg="${k}"] button`).forEach(b => { const on = b.dataset.value === look[k]; b.classList.toggle('on', on); b.setAttribute('aria-checked', String(on)); });
    for (const k of ['accent', 'base']) { card.querySelectorAll(`[data-swatch="${k}"] button`).forEach(b => b.classList.toggle('on', b.dataset.value === look[k])); const p = card.querySelector(`[data-swatch="${k}"] input`); if (p && document.activeElement !== p) p.value = look[k] || '#000000'; }
    const r = card.querySelector('#l20-radius'); if (document.activeElement !== r) r.value = String(look.radius ?? 10);
    card.querySelector('#l20-glass').setAttribute('aria-checked', String(Boolean(look.glass)));
    const pv = card.querySelector('.l20-preview');
    pv.style.setProperty('--pa', look.accent); pv.style.setProperty('--pb', look.base); pv.style.setProperty('--pr', (look.radius ?? 10) + 'px');
    pv.dataset.tabs = look.tabs; pv.dataset.address = look.address; pv.dataset.font = look.font; pv.dataset.glass = String(Boolean(look.glass));
  }
  function settingsSection(id, title, keywords, html) {
    const sec = el('section', 'settings-section'); sec.id = id; sec.hidden = true; sec.dataset.keywords = keywords;
    sec.innerHTML = `<h2>${title}</h2>${html}`;
    $('#settings-empty')?.before(sec);
    return sec;
  }
  function buildSettings() {
    const nav = document.querySelector('#page-settings .sidebar nav, .sidebar nav');
    if (settingsBuilt || !nav || !$('#appearance')) return;
    settingsBuilt = true;
    // new sections
    settingsSection('memory20', t('Pamięć i wydajność'), 'ram pamięć wydajność usypianie limit karty memory', `
      <div class="settings-card">
        <div class="setting-row"><div><h3>${t('Usypiaj karty w tle')}</h3><p>${t('Nieużywane karty zwalniają pamięć. Karty z dźwiękiem i przypięte zostają aktywne.')}</p></div><select id="s20-auto" aria-label="${t('Usypiaj karty w tle')}"><option value="0">${t('Nigdy')}</option><option value="5">5 min</option><option value="10">10 min</option><option value="15">15 min</option><option value="30">30 min</option><option value="60">60 min</option></select></div>
        <div class="setting-row"><div><h3>${t('Limit pamięci')}</h3><p id="s20-soft-text"></p></div><button class="switch" role="switch" id="s20-soft" aria-label="${t('Limit pamięci')}"><span></span></button></div>
      </div>
      <div class="settings-card import-promo"><span class="promo-icon"><svg><use href="#i-control"/></svg></span><div><h3>Orbit Control</h3><p>${t('Zobacz, ile pamięci zajmuje każda karta, i zwolnij ją jednym kliknięciem.')}</p><a class="button secondary" href="orbit://control">${t('Otwórz Orbit Control')}</a></div></div>`);
    settingsSection('autofill20', t('Adresy i autouzupełnianie'), 'autouzupełnianie formularze adres e-mail telefon autofill', `
      <div class="settings-card"><div class="setting-row"><div><h3>${t('Zapisane adresy')}</h3><p id="s20-autofill-text"></p></div><a class="button secondary" href="orbit://autofill">${t('Zarządzaj')}</a></div></div>
      <p class="section-note">${t('Dane są szyfrowane przez Windows i wypełniane dopiero po kliknięciu przycisku Wypełnij przy polu formularza. Hasła i karty płatnicze nie są zapisywane.')}</p>`);
    settingsSection('time20', t('Czas na stronach'), 'czas limit strony screen time dzienny', `
      <div class="settings-card"><div class="setting-row"><div><h3>${t('Dzisiaj w przeglądarce')}</h3><p id="s20-time-text"></p></div><a class="button secondary" href="orbit://screen-time">${t('Pokaż szczegóły')}</a></div></div>
      <p class="section-note">${t('Czas liczy się tylko wtedy, gdy okno Orbit jest aktywne i korzystasz z komputera. Dane zostają na tym urządzeniu.')}</p>`);
    $('#s20-auto').addEventListener('change', e => act('memory-settings', { autoMinutes: Number(e.target.value) }));
    $('#s20-soft').addEventListener('click', e => act('memory-settings', { softLimit: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
    // appearance: custom look editor
    const appearanceCard = $('#appearance .settings-card');
    (appearanceCard || $('#appearance h2')).after(lookEditor());
    // "Sleep tabs" toggle is replaced by the memory section
    $('[data-toggle="sleepingTabs"]')?.closest('.setting-row')?.setAttribute('hidden', '');
    // grouped navigation
    const buttons = Object.fromEntries([...nav.querySelectorAll('button[data-category]')].map(b => [b.dataset.category, b]));
    const add = (id, icon, label) => {
      const b = el('button'); b.type = 'button'; b.dataset.category = id; b.append(glyph(icon), document.createTextNode(label));
      b.addEventListener('click', () => {
        history.replaceState(null, '', '#' + id);
        document.querySelectorAll('.settings-section').forEach(s => { s.hidden = s.id !== id; });
        nav.querySelectorAll('button').forEach(x => x.classList.toggle('active', x === b));
        document.body.dataset.settingsCategory = id;
        const search = $('#settings-search'); if (search) search.value = '';
        window.scrollTo(0, 0);
      });
      buttons[id] = b;
    };
    add('memory20', 'ram', t('Pamięć i wydajność'));
    add('autofill20', 'note', t('Adresy i autouzupełnianie'));
    add('time20', 'history', t('Czas na stronach'));
    const groups = [
      [t('Podstawowe'), ['general', 'browsing', 'appearance', 'languages-settings']],
      [t('Prywatność'), ['privacy', 'autofill20']],
      [t('Wydajność'), ['memory20', 'tabs-settings', 'time20']],
      [t('Dane i system'), ['downloads-settings', 'import-settings', 'updates-settings', 'ai-settings']],
    ];
    const used = new Set();
    const loose = [...nav.children].filter(n => !n.dataset.category);
    nav.replaceChildren();
    for (const [label, ids] of groups) {
      nav.append(el('span', 'nav-group20', label));
      for (const id of ids) { if (buttons[id]) { nav.append(buttons[id]); used.add(id); } if (id === 'appearance') nav.append(...loose); }
    }
    for (const [id, b] of Object.entries(buttons)) if (!used.has(id)) nav.append(b);
    const hash = location.hash.slice(1);
    if (['memory20', 'autofill20', 'time20'].includes(hash)) buttons[hash].click();
    buildSettings21();
  }
  /* ---------- 0.21: search engines, passwords, zoom, clearing data ---------- */
  const ENGINES = { duckduckgo: 'DuckDuckGo', google: 'Google', bing: 'Bing', brave: 'Brave Search', ecosia: 'Ecosia', startpage: 'Startpage', yandex: 'Yandex', custom: t('Własna wyszukiwarka') };
  function switchRow(id, title, desc) {
    const row = el('div', 'setting-row');
    row.innerHTML = `<div><h3>${title}</h3><p>${desc}</p></div><button class="switch" role="switch" id="${id}" aria-label="${title}"><span></span></button>`;
    return row;
  }
  function buildSettings21() {
    const select = $('#search-engine');
    if (select && !select.dataset.x21) {
      select.dataset.x21 = '1';
      select.replaceChildren(...Object.entries(ENGINES).map(([v, label]) => { const o = el('option', '', label); o.value = v; return o; }));
      const row = select.closest('.setting-row');
      const custom = el('div', 'setting-row setting-column'); custom.id = 's21-custom-row'; custom.hidden = true;
      custom.innerHTML = `<div><h3>${t('Adres własnej wyszukiwarki')}</h3><p>${t('Wklej adres wyników z %s w miejscu zapytania, np. https://szukaj.example/?q=%s')}</p></div><form id="s21-custom-form" class="inline-form"><input id="s21-custom" spellcheck="false" placeholder="https://…?q=%s" aria-label="${t('Adres własnej wyszukiwarki')}"><button class="button secondary" type="submit">${t('Zapisz')}</button></form><p class="s21-error" id="s21-custom-error" role="alert"></p>`;
      row.after(custom);
      const kw = el('div', 'setting-row');
      kw.innerHTML = `<div><h3>${t('Skróty wyszukiwania')}</h3><p><span>${t('Wpisz skrót i spację na pasku adresu:')}</span> <code>yt</code> YouTube · <code>wiki</code> Wikipedia · <code>gh</code> GitHub · <code>maps</code> <span>${t('Mapy')}</span> · <code>tr</code> <span>${t('Tłumacz')}</span> · <code>g</code> Google · <code>b</code> Bing · <code>d</code> DuckDuckGo</p></div>`;
      custom.after(kw);
      select.addEventListener('change', e => {
        e.stopImmediatePropagation();
        if (select.value === 'custom' && !state?.preferences?.customSearch) { $('#s21-custom-row').hidden = false; $('#s21-custom').focus(); return; }
        act('preferences', { searchEngine: select.value });
      }, true);
      $('#s21-custom-form').addEventListener('submit', async e => {
        e.preventDefault();
        const v = $('#s21-custom').value.trim();
        const okTpl = /^https:\/\/\S+$/.test(v) && v.split('%s').length === 2;
        $('#s21-custom-error').textContent = okTpl ? '' : t('Adres musi zaczynać się od https:// i zawierać %s.');
        if (okTpl) await act('preferences', { customSearch: v, searchEngine: 'custom' });
      });
      const zoomRow = switchRow('s21-zoom', t('Pamiętaj powiększenie stron'), t('Każda witryna zachowuje własne powiększenie (Ctrl + kółko myszy).'));
      const zoomClear = btn('button subtle', t('Wyczyść'), () => act('zoom-sites-clear')); zoomClear.id = 's21-zoom-clear';
      zoomRow.querySelector('.switch').before(zoomClear);
      ($('#default-zoom')?.closest('.setting-row') || kw).after(zoomRow);
      $('#s21-zoom').addEventListener('click', e => act('preferences', { rememberZoom: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
    }
    const privacy = $('#privacy .settings-card');
    if (privacy && !$('#s21-passwords')) {
      const pw = switchRow('s21-passwords', t('Proponuj zapisywanie haseł'), t('Po zalogowaniu Orbit zapyta, czy zapamiętać hasło, i wypełni je przy następnej wizycie. Hasła są szyfrowane w profilu Windows.'));
      privacy.prepend(pw);
      $('#s21-passwords').addEventListener('click', e => act('preferences', { savePasswords: e.currentTarget.getAttribute('aria-checked') !== 'true' }));
      const card = el('div', 'settings-card s21-clear'); card.id = 's21-clear';
      const kinds = [['history', t('Historia przeglądania'), true], ['downloads', t('Lista pobranych plików'), true], ['cookies', t('Ciasteczka i dane witryn'), false], ['cache', t('Obrazy i pliki w pamięci podręcznej'), true], ['passwords', t('Zapisane hasła'), false], ['siteTime', t('Czas na stronach (tylko „Od początku”)'), false]];
      card.innerHTML = `<div class="setting-row setting-column"><div><h3>${t('Wyczyść dane przeglądania')}</h3><p>${t('Wybierz zakres czasu i rodzaj danych. Skrót: Ctrl+Shift+Delete.')}</p></div>
        <label class="s21-range">${t('Zakres czasu')} <select id="s21-range"><option value="hour">${t('Ostatnia godzina')}</option><option value="day">${t('Ostatnie 24 godziny')}</option><option value="week">${t('Ostatnie 7 dni')}</option><option value="month">${t('Ostatnie 4 tygodnie')}</option><option value="all">${t('Od początku')}</option></select></label>
        <div class="s21-kinds">${kinds.map(([k, l, c]) => `<label><input type="checkbox" data-kind="${k}"${c ? ' checked' : ''}><span>${l}</span></label>`).join('')}</div>
        <div class="s21-clear-actions"><button class="button primary" type="button" id="s21-clear-go">${t('Wyczyść dane')}</button><span id="s21-clear-status" role="status"></span></div></div>`;
      privacy.after(card);
      $('#s21-clear-go').addEventListener('click', async () => {
        const v = { range: $('#s21-range').value };
        card.querySelectorAll('[data-kind]').forEach(b => { v[b.dataset.kind] = b.checked; });
        if (v.passwords && !confirm(t('Usunąć zapisane hasła z wybranego okresu? Tego nie można cofnąć.'))) return;
        await act('clear-data', v);
      });
    }
  }
  function renderSettings21(s) {
    const p = s.preferences || {};
    const select = $('#search-engine'); if (select && document.activeElement !== select) select.value = p.searchEngine || 'duckduckgo';
    const row = $('#s21-custom-row'); if (row && !row.contains(document.activeElement)) { row.hidden = p.searchEngine !== 'custom'; const i = $('#s21-custom'); if (i) i.value = p.customSearch || ''; }
    $('#s21-zoom')?.setAttribute('aria-checked', String(p.rememberZoom !== false));
    const zc = $('#s21-zoom-clear'); if (zc) { const n = s.x21?.zoomSites || 0; zc.hidden = !n; zc.textContent = `${t('Wyczyść')} (${n})`; }
    $('#s21-passwords')?.setAttribute('aria-checked', String(p.savePasswords !== false));
    const st = $('#s21-clear-status'), c = s.x21?.cleared;
    if (st) st.textContent = !c || Date.now() - c.at > 60000 ? '' : c.pending ? t('Czyszczenie…') : c.ok === false ? t(c.error || 'Nie udało się wyczyścić wszystkich danych.') : t('Wyczyszczono.');
  }
  function renderSettings(s) {
    buildSettings();
    if (!settingsBuilt) return;
    const m = s.x20?.memory || {};
    const auto = $('#s20-auto'); if (auto && document.activeElement !== auto) auto.value = String(m.autoMinutes ?? 15);
    $('#s20-soft')?.setAttribute('aria-checked', String(Boolean(m.softLimit)));
    const st = $('#s20-soft-text'); if (st) st.textContent = `${t('Po przekroczeniu')} ${mib(m.softMiB || 2048)} ${t('Orbit zwalnia najdawniej używane karty. Próg zmienisz w Orbit Control.')}`;
    const n = s.x20?.autofillCount || 0;
    const at = $('#s20-autofill-text'); if (at) at.textContent = n ? `${n} ${t('zapisanych profili')}` : t('Brak zapisanych adresów.');
    const tt = $('#s20-time-text'); if (tt) { const tm = s.x20?.time; tt.textContent = tm?.activeHost ? `${tm.activeHost}: ${minutes(tm.activeSeconds || 0)}` : t('Ustaw dzienne limity dla wybranych stron.'); }
    if (!lookDraft || JSON.stringify(lookDraft) === JSON.stringify(s.x20?.look)) lookDraft = null;
    renderLook(lookDraft || s.x20?.look);
    renderSettings21(s);
  }

  /* =================== Appearance popup: link to the editor =================== */
  function renderAppearance() {
    const pageEl = $('#page-appearance');
    if (!pageEl || $('#appearance-look20')) return;
    const a = el('a', 'appearance-more appearance-look20'); a.id = 'appearance-look20'; a.href = 'orbit://settings#appearance';
    a.append(glyph('settings'), document.createTextNode(t('Własny wygląd: kolory, karty, czcionka')));
    pageEl.querySelector('.appearance-more')?.before(a);
  }

  /* =================== Split picker =================== */
  const sp = { side: 'right', vertical: false, query: '', built: false, sel: 0 };
  function buildSplit() {
    const pageEl = $('#page-split-picker');
    if (!pageEl || sp.built) return;
    sp.built = true;
    pageEl.classList.add('sp20-page');
    const box = el('div', 'sp20');
    box.innerHTML = `<div class="sp20-head"><h2>${t('Podzielony widok')}</h2><button class="icon-button" type="button" id="sp20-close" aria-label="${t('Zamknij')}"><svg><use href="#i-close"/></svg></button></div>
      <div class="sp20-layout" role="radiogroup" aria-label="${t('Układ')}">
        <button type="button" data-layout="right"><span class="sp20-mini h"><i></i><i class="new"></i></span>${t('Po prawej')}</button>
        <button type="button" data-layout="left"><span class="sp20-mini h"><i class="new"></i><i></i></span>${t('Po lewej')}</button>
        <button type="button" data-layout="bottom"><span class="sp20-mini v"><i></i><i class="new"></i></span>${t('Na dole')}</button>
        <button type="button" data-layout="top"><span class="sp20-mini v"><i class="new"></i><i></i></span>${t('Na górze')}</button>
      </div>
      <label class="sp20-search"><svg><use href="#i-search"/></svg><input id="sp20-input" placeholder="${t('Szukaj karty lub wpisz adres')}" autocomplete="off" spellcheck="false"></label>
      <div class="sp20-list" id="sp20-list" role="listbox"></div>`;
    pageEl.append(box);
    $('#sp20-close').addEventListener('click', () => act('app-close'));
    box.querySelectorAll('[data-layout]').forEach(b => b.addEventListener('click', () => {
      const v = b.dataset.layout; sp.vertical = v === 'top' || v === 'bottom'; sp.side = v === 'left' || v === 'top' ? 'left' : 'right'; renderSplitPicker(state);
    }));
    const input = $('#sp20-input');
    input.addEventListener('input', () => { sp.query = input.value; sp.sel = 0; renderSplitPicker(state); });
    input.addEventListener('keydown', e => {
      const items = [...document.querySelectorAll('#sp20-list .sp20-item')];
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); sp.sel = Math.max(0, Math.min(items.length - 1, sp.sel + (e.key === 'ArrowDown' ? 1 : -1))); items.forEach((it, i) => it.classList.toggle('sel', i === sp.sel)); items[sp.sel]?.scrollIntoView({ block: 'nearest' }); }
      else if (e.key === 'Enter') { e.preventDefault(); items[sp.sel]?.click(); }
    });
  }
  let spSig = '';
  function renderSplitPicker(s) {
    buildSplit();
    if (!s) return;
    const layout = sp.vertical ? (sp.side === 'left' ? 'top' : 'bottom') : sp.side;
    document.querySelectorAll('.sp20-layout [data-layout]').forEach(b => { const on = b.dataset.layout === layout; b.classList.toggle('on', on); b.setAttribute('aria-checked', String(on)); });
    const q = sp.query.trim().toLowerCase();
    const tabs = (s.tabs || []).filter(x => x.id !== s.contextTab && !x.frozen && !x.url.startsWith('orbit:'));
    const shown = tabs.filter(x => !q || `${x.title} ${x.url}`.toLowerCase().includes(q));
    const sig = JSON.stringify([shown.map(x => [x.id, x.title, x.url]), q, layout, sp.sel, locale()]);
    if (sig === spSig) return;
    spSig = sig;
    const list = $('#sp20-list'); list.replaceChildren();
    const pick = { side: sp.side, vertical: sp.vertical };
    for (const tab of shown) {
      const item = el('button', 'sp20-item'); item.type = 'button'; item.setAttribute('role', 'option');
      const text = el('span', 'sp20-text'); const title = el('b', '', tab.title || host(tab.url)); title.setAttribute('data-user-content', ''); const sub = el('small', '', host(tab.url)); sub.setAttribute('translate', 'no');
      text.append(title, sub);
      item.append(favicon(tab.url), text);
      item.addEventListener('click', () => act('split-pick', { id: tab.id, ...pick }));
      list.append(item);
    }
    if (q) {
      const item = el('button', 'sp20-item sp20-new'); item.type = 'button'; item.setAttribute('role', 'option');
      const ico = el('span', 'f20-favicon'); ico.append(glyph(/^[\w-]+(\.[\w-]+)+/.test(q) || q.includes('://') ? 'globe' : 'search'));
      const text = el('span', 'sp20-text'); text.append(el('b', '', sp.query.trim()), el('small', '', t('Otwórz obok w nowej karcie')));
      item.append(ico, text);
      item.addEventListener('click', () => act('split-new', { url: sp.query.trim(), ...pick }));
      list.append(item);
    }
    if (!list.children.length) list.append(el('p', 'sp20-empty', t('Wpisz adres, aby otworzyć nową stronę obok.')));
    [...list.querySelectorAll('.sp20-item')].forEach((it, i) => it.classList.toggle('sel', i === sp.sel));
  }

  /* =================== Link preview (peek) =================== */
  function buildPeek() {
    const pageEl = $('#page-peek');
    if (!pageEl || pageEl.childElementCount) return;
    pageEl.innerHTML = `<div class="pk20-backdrop" id="pk20-backdrop"></div><div class="pk20-card" id="pk20-card"><div class="pk20-head"><span class="f20-favicon" id="pk20-icon"></span><div class="pk20-text"><b id="pk20-title" data-user-content></b><small id="pk20-url" translate="no"></small></div>
      <button class="button primary" type="button" id="pk20-open"><svg><use href="#i-arrow"/></svg>${t('Otwórz w karcie')}</button>
      <button class="button secondary" type="button" id="pk20-bg">${t('Otwórz w tle')}</button>
      <button class="icon-button" type="button" id="pk20-close" aria-label="${t('Zamknij podgląd')}" title="${t('Zamknij podgląd')} (Esc)"><svg><use href="#i-close"/></svg></button></div><div class="pk20-loading"><span class="i20-spinner"></span></div></div>`;
    $('#pk20-backdrop').addEventListener('click', () => act('peek-close'));
    $('#pk20-close').addEventListener('click', () => act('peek-close'));
    $('#pk20-open').addEventListener('click', () => act('peek-open-tab'));
    $('#pk20-bg').addEventListener('click', () => act('peek-open-background'));
    addEventListener('resize', placePeek);
    placePeek();
  }
  function placePeek() {
    const card = $('#pk20-card'); if (!card) return;
    const w = innerWidth, h = innerHeight;
    const cw = Math.min(Math.max(w * 0.86, 320), 1280, w - 24);
    card.style.left = ((w - cw) / 2) + 'px'; card.style.width = cw + 'px';
    card.style.top = '20px'; card.style.height = Math.max(200, h - 40) + 'px';
  }
  function renderPeek(s) {
    buildPeek();
    const p = s.x20?.peek;
    if (!p) return;
    $('#pk20-title').textContent = p.title && p.title !== p.url ? p.title : host(p.url);
    $('#pk20-url').textContent = p.url;
    const icon = $('#pk20-icon'); if (icon.dataset.url !== p.url) { icon.dataset.url = p.url; window.OrbitFavicon?.set(icon, p.url); }
  }

  /* =================== Autofill: picker popup and manager =================== */
  const FIELDS = [['label', 'Nazwa profilu', 'np. Dom'], ['name', 'Imię i nazwisko'], ['email', 'E-mail'], ['phone', 'Telefon'], ['company', 'Firma'], ['street', 'Ulica i numer'], ['postal', 'Kod pocztowy'], ['city', 'Miasto'], ['region', 'Województwo / region'], ['country', 'Kraj']];
  const profileLine = p => [p.name, p.email, p.city].filter(Boolean).join(' · ');
  let pickSig = '';
  function renderAutofillPick(s) {
    const pageEl = $('#page-autofill-pick'); if (!pageEl) return;
    const profiles = s.x20?.profiles || [];
    const sig = JSON.stringify([profiles, locale()]);
    if (sig === pickSig) return;
    pickSig = sig;
    pageEl.replaceChildren();
    const head = el('div', 'af20-pick-head'); head.append(glyph('note'), el('b', '', t('Wypełnij formularz')));
    pageEl.append(head);
    profiles.forEach((p, i) => {
      const b = el('button', 'af20-pick'); b.type = 'button';
      const text = el('span', 'af20-pick-text'); const l = el('b', '', p.label || p.name || p.email || t('Profil')); l.setAttribute('data-user-content', ''); const sub = el('small', '', profileLine(p)); sub.setAttribute('data-user-content', '');
      text.append(l, sub); b.append(el('span', 'af20-avatar', (p.label || p.name || '?').slice(0, 1).toUpperCase()), text);
      b.addEventListener('click', () => act('autofill-fill', i));
      pageEl.append(b);
    });
    const manage = btn('af20-manage', t('Zarządzaj adresami'), () => act('navigate', 'orbit://autofill'), 'settings');
    pageEl.append(manage);
    setTimeout(() => pageEl.querySelector('.af20-pick')?.focus(), 0);
  }
  const af = { editing: -1, built: false };
  function buildAutofill() {
    const pageEl = $('#page-autofill');
    if (!pageEl || af.built) return;
    af.built = true;
    pageEl.innerHTML = `<div class="page-heading"><div><h1>${t('Adresy i autouzupełnianie')}</h1><p class="page-lead">${t('Zapisz dane, które często wpisujesz w formularzach.')}</p></div><button class="button primary" type="button" id="af20-new"><svg><use href="#i-plus"/></svg>${t('Dodaj profil')}</button></div>
      <div class="af20-safe"><svg><use href="#i-lock"/></svg><p>${t('Profile są szyfrowane kluczem Twojego konta Windows. Orbit wypełnia pola dopiero, gdy klikniesz Wypełnij obok pola i wybierzesz profil.')}</p></div>
      <div id="af20-list" class="af20-list"></div>
      <p id="af20-empty" class="af20-empty" hidden>${t('Nie masz jeszcze zapisanych profili.')}</p>
      <form id="af20-form" class="settings-card af20-form" hidden><h2 id="af20-form-title"></h2><div class="af20-grid"></div><div class="af20-form-actions"><button class="button primary" type="submit">${t('Zapisz')}</button><button class="button secondary" type="button" id="af20-cancel">${t('Anuluj')}</button></div></form>`;
    const grid = pageEl.querySelector('.af20-grid');
    for (const [key, label, ph] of FIELDS) {
      const l = el('label', 'af20-field' + (key === 'street' || key === 'label' ? ' wide' : ''));
      const input = el('input'); input.name = key; input.maxLength = key === 'street' ? 200 : 120; input.autocomplete = 'off'; if (ph) input.placeholder = t(ph);
      if (key === 'email') input.type = 'email'; if (key === 'phone') input.type = 'tel';
      l.append(el('span', '', t(label)), input); grid.append(l);
    }
    $('#af20-new').addEventListener('click', () => openForm(-1));
    $('#af20-cancel').addEventListener('click', () => { $('#af20-form').hidden = true; });
    $('#af20-form').addEventListener('submit', async e => {
      e.preventDefault();
      const data = {}; for (const [key] of FIELDS) data[key] = e.target.elements[key].value;
      if (af.editing >= 0) data.index = af.editing;
      await act('autofill-save', data);
      $('#af20-form').hidden = true;
    });
  }
  function openForm(index) {
    af.editing = index;
    const form = $('#af20-form'); form.hidden = false;
    const p = (state?.x20?.profiles || [])[index] || {};
    for (const [key] of FIELDS) form.elements[key].value = p[key] || '';
    $('#af20-form-title').textContent = index >= 0 ? t('Edytuj profil') : t('Nowy profil');
    form.elements.label.focus();
    form.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }
  let afSig = '';
  function renderAutofill(s) {
    buildAutofill();
    const profiles = s.x20?.profiles || [];
    $('#af20-empty').hidden = profiles.length > 0;
    const sig = JSON.stringify([profiles, locale()]);
    if (sig === afSig) return;
    afSig = sig;
    const list = $('#af20-list'); list.replaceChildren();
    profiles.forEach((p, i) => {
      const card = el('article', 'af20-card');
      const top = el('div', 'af20-card-top');
      const title = el('b', '', p.label || p.name || t('Profil')); title.setAttribute('data-user-content', '');
      top.append(el('span', 'af20-avatar', (p.label || p.name || '?').slice(0, 1).toUpperCase()), title);
      const edit = btn('icon-button', '', () => openForm(i), 'edit'); edit.title = t('Edytuj'); edit.setAttribute('aria-label', edit.title);
      const del = btn('icon-button', '', () => act('autofill-delete', i), 'trash'); del.title = t('Usuń'); del.setAttribute('aria-label', del.title);
      top.append(edit, del);
      const body = el('p', ''); body.setAttribute('data-user-content', '');
      body.textContent = [p.name, p.email, p.phone, p.company, [p.street, [p.postal, p.city].filter(Boolean).join(' '), p.region, p.country].filter(Boolean).join(', ')].filter(Boolean).join('\n');
      card.append(top, body);
      list.append(card);
    });
  }

  /* =================== Screen time =================== */
  let stBuilt = false, stSig = '';
  function buildScreenTime() {
    const pageEl = $('#page-screen-time');
    if (!pageEl || stBuilt) return;
    stBuilt = true;
    pageEl.innerHTML = `<div class="page-heading"><div><h1>${t('Czas na stronach')}</h1><p class="page-lead">${t('Ile czasu spędzasz na stronach i dzienne limity.')}</p></div><button class="button secondary" type="button" id="st20-reset"><svg><use href="#i-trash"/></svg>${t('Wyczyść dane')}</button></div>
      <div class="st20-top"><div class="settings-card st20-today"><span>${t('Dzisiaj')}</span><b id="st20-total">0 min</b><small id="st20-avg"></small></div><div class="settings-card st20-week"><span>${t('Ostatnie 7 dni')}</span><div id="st20-chart" class="st20-chart"></div></div></div>
      <div class="settings-card"><h2>${t('Najczęściej dzisiaj')}</h2><div id="st20-hosts" class="st20-hosts"></div><p id="st20-none" class="x18-hint" hidden>${t('Dzisiaj nie odwiedzono jeszcze żadnej strony.')}</p></div>
      <div class="settings-card"><h2>${t('Dzienne limity')}</h2><p class="x18-hint">${t('Po wyczerpaniu limitu strona zostanie zasłonięta. Możesz dodać 5 minut albo zamknąć kartę.')}</p>
      <form id="st20-form" class="st20-form"><input id="st20-host" placeholder="${t('np. youtube.com')}" autocomplete="off" spellcheck="false" aria-label="${t('Domena')}"><select id="st20-min" aria-label="${t('Limit')}"><option value="15">15 min</option><option value="30" selected>30 min</option><option value="45">45 min</option><option value="60">1 h</option><option value="90">1 h 30 min</option><option value="120">2 h</option><option value="180">3 h</option></select><button class="button primary" type="submit">${t('Ustaw limit')}</button></form>
      <div id="st20-limits" class="st20-limits"></div></div>`;
    $('#st20-reset').addEventListener('click', () => { if (confirm(t('Usunąć zapisany czas na stronach?'))) act('time-reset'); });
    $('#st20-form').addEventListener('submit', async e => { e.preventDefault(); const h = $('#st20-host').value.trim(); if (!h) return; await act('time-limit', { host: h, minutes: Number($('#st20-min').value) }); $('#st20-host').value = ''; });
  }
  function renderScreenTime(s) {
    buildScreenTime();
    const data = s.x20?.screenTime;
    if (!data) return;
    const sig = JSON.stringify([data, locale()]);
    if (sig === stSig) return;
    stSig = sig;
    const days = data.days || [];
    const todayHosts = days.find(d => d.day === data.today)?.hosts || {};
    const total = Object.values(todayHosts).reduce((a, b) => a + b, 0);
    $('#st20-total').textContent = minutes(total);
    const week = [];
    for (let i = 6; i >= 0; i--) { const d = new Date(data.today + 'T12:00:00'); d.setDate(d.getDate() - i); const key = d.toISOString().slice(0, 10); const hosts = days.find(x => x.day === key)?.hosts || {}; week.push([d, Object.values(hosts).reduce((a, b) => a + b, 0)]); }
    const avg = week.reduce((a, [, v]) => a + v, 0) / 7;
    $('#st20-avg').textContent = `${t('Średnio')} ${minutes(avg)} ${t('dziennie')}`;
    const max = Math.max(1800, ...week.map(([, v]) => v));
    const chart = $('#st20-chart'); chart.replaceChildren();
    for (const [d, v] of week) {
      const col = el('div', 'st20-col'); const bar = el('i'); bar.style.height = Math.max(2, v / max * 100) + '%'; bar.title = minutes(v);
      col.append(bar, el('span', '', d.toLocaleDateString(locale(), { weekday: 'short' })));
      chart.append(col);
    }
    const hosts = Object.entries(todayHosts).sort((a, b) => b[1] - a[1]).slice(0, 12);
    $('#st20-none').hidden = hosts.length > 0;
    const hb = $('#st20-hosts'); hb.replaceChildren();
    const top = hosts[0]?.[1] || 1;
    for (const [h, secs] of hosts) {
      const limit = data.limits?.[h];
      const row = el('div', 'st20-host');
      const name = el('span', 'st20-name'); name.append(favicon('https://' + h + '/'), el('b', '', h)); name.querySelector('b').setAttribute('translate', 'no');
      const meter = el('i', 'st20-meter' + (limit && secs >= limit * 60 ? ' over' : '')); const fill = el('i'); fill.style.width = Math.max(2, secs / top * 100) + '%'; meter.append(fill);
      const val = el('span', 'st20-val', minutes(secs) + (limit ? ` / ${minutes(limit * 60)}` : ''));
      const set = btn('text-button st20-set', limit ? t('Zmień limit') : t('Ustaw limit'), () => { $('#st20-host').value = h; $('#st20-host').focus(); });
      row.append(name, meter, val, set);
      hb.append(row);
    }
    const lb = $('#st20-limits'); lb.replaceChildren();
    for (const [h, m] of Object.entries(data.limits || {}).sort()) {
      const used = todayHosts[h] || 0;
      const row = el('div', 'st20-limit');
      const name = el('span', 'st20-name'); name.append(favicon('https://' + h + '/'), el('b', '', h));
      const left = Math.max(0, m * 60 - used);
      const info = el('span', 'st20-val', `${minutes(m * 60)} · ${left > 0 ? t('zostało') + ' ' + minutes(left) : t('wykorzystany')}`);
      const rm = btn('icon-button', '', () => act('time-limit', { host: h, minutes: 0 }), 'close'); rm.title = t('Usuń limit'); rm.setAttribute('aria-label', rm.title);
      row.append(name, info, rm);
      lb.append(row);
    }
  }

  /* =================== routing =================== */
  function render(s) {
    if (!s) return;
    state = s;
    applyLook(s.x20?.look);
    const p = page();
    if (p !== lastPage) opened(p);
    try {
      if (p === 'control') renderControl(s);
      else if (p === 'import') renderImport(s);
      else if (p === 'settings') renderSettings(s);
      else if (p === 'appearance') renderAppearance();
      else if (p === 'split-picker') renderSplitPicker(s);
      else if (p === 'peek') renderPeek(s);
      else if (p === 'autofill-pick') renderAutofillPick(s);
      else if (p === 'autofill') renderAutofill(s);
      else if (p === 'screen-time') renderScreenTime(s);
    } catch (e) { console.error('features20', e); }
  }
  function opened(p) {
    lastPage = p;
    if (p === 'import') { imp.step = 'pick'; imp.file = false; imp.busy = false; act('import-sources'); }
    if (p === 'split-picker') { sp.query = ''; sp.sel = 0; sp.side = 'right'; sp.vertical = Boolean(state?.x20?.split?.vertical); spSig = ''; setTimeout(() => { const i = $('#sp20-input'); if (i) { i.value = ''; i.focus(); } }, 0); }
    if (p === 'autofill-pick') pickSig = '';
    if (p === 'peek') placePeek();
  }
  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { const r = route(...args); opened(args[0]); if (args[3]) render(args[3]); return r; };
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && page() === 'peek') act('peek-close'); });
  api.onState(render);
  opened(page());
})();
