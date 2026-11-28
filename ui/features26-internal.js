// Orbit 0.25 — orbit://phone: connect Orbit for Android over the local network.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.setAttribute('aria-hidden', 'true'); s.append(u); return s; };
  const page = () => document.body.dataset.page;
  let built = false, sig = '', opened = false, resetArmed = 0;

  function qrSvg(rows) {
    const n = rows.length, q = 4, size = n + q * 2;
    let d = '';
    rows.forEach((row, y) => { for (let x = 0; x < n; x++) if (row[x] === '1') d += `M${x + q} ${y + q}h1v1h-1z`; });
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    s.setAttribute('viewBox', `0 0 ${size} ${size}`); s.setAttribute('shape-rendering', 'crispEdges'); s.setAttribute('role', 'img'); s.setAttribute('aria-label', t('Kod QR do połączenia telefonu'));
    s.innerHTML = `<rect width="${size}" height="${size}" fill="#fff"/><path d="${d}" fill="#000"/>`;
    return s;
  }

  function build() {
    const root = $('#page-phone'); if (!root || built) return;
    built = true;
    root.innerHTML = `<div class="page-heading"><div><h1>${t('Połącz telefon')}</h1><p class="page-lead">${t('Zakładki i otwarte karty przechodzą między Orbit na komputerze i Orbit na Androidzie bezpośrednio przez Twoją sieć Wi-Fi, zaszyfrowane, bez żadnego serwera.')}</p></div></div>
      <div class="settings-card ph26-card">
        <div class="ph26-code" id="ph26-code"></div>
        <div class="ph26-steps">
          <h2>${t('Jak połączyć')}</h2>
          <ol><li>${t('Otwórz Orbit na telefonie.')}</li><li>${t('Wejdź w Menu → Ustawienia → Połącz z komputerem.')}</li><li>${t('Zeskanuj ten kod. Później wystarczy „Synchronizuj teraz”, gdy ta strona jest otwarta.')}</li></ol>
          <p class="x18-hint" id="ph26-status" role="status"></p>
          <p class="x18-hint">${t('Telefon i komputer muszą być w tej samej sieci. Windows może zapytać o dostęp Orbit do sieci prywatnej — zezwól na niego.')}</p>
          <button class="button secondary" type="button" id="ph26-reset">${t('Nowy kod (rozłącz telefon)')}</button>
        </div>
      </div>
      <div class="settings-card ph26-last" id="ph26-last" hidden>
        <div class="ph26-last-head"><div><h2 id="ph26-device"></h2><p class="x18-hint" id="ph26-summary"></p></div><button class="button secondary" type="button" id="ph26-all">${t('Otwórz wszystkie')}</button></div>
        <div class="ph26-tabs" id="ph26-tabs" role="list"></div>
      </div>`;
    $('#ph26-reset').onclick = e => {
      const b = e.currentTarget;
      if (Date.now() - resetArmed < 4000) { resetArmed = 0; b.textContent = t('Nowy kod (rozłącz telefon)'); b.classList.remove('danger'); act('phone26-reset'); return; }
      resetArmed = Date.now(); b.textContent = t('Kliknij ponownie — telefon trzeba będzie połączyć od nowa'); b.classList.add('danger');
      setTimeout(() => { if (resetArmed && Date.now() - resetArmed >= 4000) { resetArmed = 0; b.textContent = t('Nowy kod (rozłącz telefon)'); b.classList.remove('danger'); } }, 4100);
    };
    $('#ph26-all').onclick = () => act('phone26-all');
  }

  function ago(ms) {
    const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
    if (s < 60) return t('przed chwilą');
    if (s < 3600) return t('{n} min temu').replace('{n}', Math.round(s / 60));
    return new Date(ms).toLocaleString(document.documentElement.lang || undefined, { dateStyle: 'medium', timeStyle: 'short' });
  }

  function render(s) {
    if (!s || page() !== 'phone') { opened = false; return; }
    build();
    if (!opened) { opened = true; act('phone26-open'); }
    const x = s.x26; if (!x) return;
    const key = JSON.stringify([x, document.documentElement.lang, Math.floor(Date.now() / 30000)]);
    if (key === sig) return; sig = key;
    const code = $('#ph26-code'); code.replaceChildren();
    if (x.qr) code.append(qrSvg(x.qr));
    else { const p = el('div', 'ph26-placeholder'); p.append(glyph('qr')); code.append(p); }
    code.dataset.test = x.test || '';
    const status = $('#ph26-status');
    status.classList.toggle('ph26-error', !!x.error);
    status.textContent = x.error === 'network' ? t('Ten komputer nie jest połączony z żadną siecią. Połącz go z Wi-Fi lub kablem i otwórz tę stronę ponownie.')
      : x.error === 'port' ? t('Orbit nie może nasłuchiwać w sieci. Sprawdź zaporę Windows i spróbuj ponownie.')
      : x.running ? t('Czeka na telefon pod adresem {a}').replace('{a}', x.address || '') : t('Łączenie…');
    const last = x.last && x.last.device ? x.last : null;
    $('#ph26-last').hidden = !last;
    if (!last) return;
    $('#ph26-device').textContent = last.device;
    $('#ph26-summary').textContent = t('Ostatnia synchronizacja: {t}. Nowe zakładki w folderze „Telefon”: {a}. Wysłano na telefon — zakładki: {b}, karty: {c}.')
      .replace('{t}', ago(last.time)).replace('{a}', last.added || 0).replace('{b}', last.sentBookmarks || 0).replace('{c}', last.sentTabs || 0);
    const list = $('#ph26-tabs'); list.replaceChildren();
    const tabs = last.tabs || [];
    $('#ph26-all').hidden = !tabs.length;
    if (!tabs.length) list.append(el('p', 'x18-hint', t('Na telefonie nie ma otwartych kart.')));
    for (const tab of tabs) {
      const row = el('button', 'ph26-tab'); row.type = 'button'; row.setAttribute('role', 'listitem');
      const fav = el('span', 'bookmark-favicon'); window.OrbitFavicon?.set(fav, tab.url);
      const text = el('span', 'ph26-tab-text');
      const title = el('b', '', tab.title || tab.url), url = el('small', '', tab.url);
      title.dataset.userContent = 'true'; url.dataset.userContent = 'true';
      text.append(title, url); row.append(fav, text);
      row.onclick = () => act('phone26-tab', tab.url);
      list.append(row);
    }
  }

  /* menu row */
  function installMenu() {
    const box = $('#browser-menu');
    if (!box || box.querySelector('[data-orbit26]')) return;
    const b = el('button', 'menu-row'); b.dataset.orbit26 = 'phone';
    b.append(glyph('qr'), document.createTextNode(t('Połącz telefon')));
    b.addEventListener('click', () => act('navigate', 'orbit://phone'));
    const anchor = box.querySelector('[data-orbit19="tab-search"]');
    if (anchor) anchor.before(b); else box.append(b);
  }
  installMenu();
  const menuBox = $('#browser-menu'); if (menuBox) new MutationObserver(installMenu).observe(menuBox, { childList: true });

  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { const r = route(...args); sig = ''; if (args[0] !== 'phone') opened = false; if (args[3]) render(args[3]); return r; };
  api.onState(render);
})();
