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
  let state, sig = {};
  const changed = (key, value) => { const next = JSON.stringify(value); if (sig[key] === next) return false; sig[key] = next; return true; };

  /* ---------- address bar suggestions ---------- */
  const KIND = { suggest: ['search', 'Szukaj'], search: ['search', 'Szukaj'], url: ['globe', 'Otwórz'], tab: ['grid', 'Przełącz na kartę'], bookmark: ['star', 'Zakładka'], history: ['history', 'Historia'] };
  function omnibox(o) {
    const list = $('#omnibox-list');
    if (!list) return;
    if (changed('omni', [o.items, o.query])) {
      list.replaceChildren();
      o.items.forEach((item, i) => {
        const row = el('div', 'x18-omni-row'); row.setAttribute('role', 'option'); row.dataset.index = i;
        if (item.kind === 'suggest') {
          const mark = el('span', 'x18-omni-icon x22-suggest-icon');
          if (item.img) { const im = document.createElement('img'); im.src = item.img; im.alt = ''; mark.append(im); mark.classList.add('thumb'); } else mark.append(glyph('search'));
          const text = el('span', 'x18-omni-text');
          const title = el('span', 'x18-omni-title'); title.setAttribute('translate', 'no');
          const q = (o.query || '').trim(), low = item.title.toLowerCase();
          if (!item.rich && q && low.startsWith(q.toLowerCase())) { title.append(document.createTextNode(item.title.slice(0, q.length))); title.append(el('b', '', item.title.slice(q.length))); }
          else title.textContent = item.title;
          text.append(title);
          if (item.sub) { const sub = el('span', 'x18-omni-url', '– ' + item.sub); sub.setAttribute('translate', 'no'); text.append(sub); }
          row.append(mark, text);
          row.addEventListener('pointerdown', e => { e.preventDefault(); act('omnibox-pick', i); });
          list.append(row);
          return;
        }
        if (item.kind === 'answer' && window.__orbitAnswer28) {
          const row28 = window.__orbitAnswer28(item, i);
          row28.addEventListener('pointerdown', e => { e.preventDefault(); act('omnibox-pick', i); });
          list.append(row28);
          return;
        }
        const mark = el('span', 'x18-omni-icon');
        if (item.kind === 'search' || item.kind === 'url') mark.append(glyph(KIND[item.kind][0]));
        else window.OrbitFavicon?.set(mark, item.url);
        const text = el('span', 'x18-omni-text');
        const title = el('span', 'x18-omni-title', item.kind === 'search' ? item.title : (item.title || item.url));
        title.setAttribute('translate', 'no');
        const sub = el('span', 'x18-omni-url', item.kind === 'search' ? `${t('Szukaj w')} ${item.engine}` : item.url.replace(/^https?:\/\/(www\.)?/, ''));
        if (item.kind !== 'search') sub.setAttribute('translate', 'no');
        text.append(title, sub);
        const badge = el('span', 'x18-omni-kind', t(KIND[item.kind][1]));
        row.append(mark, text, badge);
        row.addEventListener('pointerdown', e => { e.preventDefault(); act('omnibox-pick', i); });
        list.append(row);
      });
    }
    list.querySelectorAll('.x18-omni-row').forEach(r => r.classList.toggle('selected', Number(r.dataset.index) === o.selected));
  }

  /* ---------- QR ---------- */
  function qr(q) {
    if (!q?.matrix || !changed('qr', q.url)) return;
    const canvas = $('#qr-canvas'), size = q.matrix.length, quiet = 3, scale = Math.floor(232 / (size + quiet * 2));
    const px = (size + quiet * 2) * scale;
    canvas.width = canvas.height = px;
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, px, px); ctx.fillStyle = '#111';
    q.matrix.forEach((row, y) => { for (let x = 0; x < row.length; x++) if (row[x] === '1') ctx.fillRect((x + quiet) * scale, (y + quiet) * scale, scale, scale); });
    $('#qr-url').textContent = q.url.replace(/^https?:\/\//, '');
    $('#qr-url').title = q.url;
  }

  /* ---------- site info ---------- */
  const PERMS = [['camera', 'Kamera'], ['microphone', 'Mikrofon'], ['geolocation', 'Lokalizacja'], ['notifications', 'Powiadomienia'], ['clipboard', 'Odczyt schowka'], ['downloads', 'Automatyczne pobieranie'], ['autoplay', 'Autoodtwarzanie']];
  function site(s) {
    if (!s || !changed('site', s)) return;
    $('#site-host').textContent = s.host || '';
    $('#site-secure').textContent = t(s.secure ? 'Połączenie jest szyfrowane (HTTPS).' : 'Połączenie nie jest szyfrowane. Nie wpisuj tu haseł ani danych kart.');
    $('#site-secure').classList.toggle('warn', !s.secure);
    $('#site-lock use').setAttribute('href', s.secure ? '#i-lock' : '#i-globe');
    const list = $('#site-perms'); list.replaceChildren();
    for (const [key, label] of PERMS) {
      const row = el('label', 'x18-perm');
      const name = el('span', '', t(label));
      const select = el('select'); select.setAttribute('aria-label', t(label));
      for (const [value, text] of [['default', 'Pytaj'], ['allow', 'Zezwalaj'], ['deny', 'Blokuj']]) { const o = el('option', '', t(text)); o.value = value; select.append(o); }
      select.value = s.permissions?.[key] || 'default';
      select.disabled = Boolean(s.unsupported);
      select.addEventListener('change', () => act('site-permission', { name: key, state: select.value }));
      row.append(name, select); list.append(row);
    }
    $('#site-note').textContent = s.unsupported ? t('Ta wersja WebView2 nie pozwala zmieniać uprawnień.') : s.loading ? t('Wczytywanie uprawnień…') : '';
    $('#site-clear').disabled = Boolean(s.cleared);
    $('#site-clear').lastChild.textContent = t(s.cleared ? 'Dane usunięte' : 'Usuń ciasteczka i dane witryny');
  }

  /* ---------- stats ---------- */
  const fmt = n => Number(n || 0).toLocaleString(window.OrbitI18n?.locale || 'pl-PL');
  function stats(s) {
    if (!s || !changed('stats', s)) return;
    $('#stats-today').textContent = fmt(s.today); $('#stats-week').textContent = fmt(s.week); $('#stats-month').textContent = fmt(s.month); $('#stats-all').textContent = fmt(s.all);
    $('#stats-split').textContent = `${t('Reklamy')}: ${fmt(s.adsAll)} · ${t('Trackery')}: ${fmt(s.trackersAll)}`;
    $('#stats-saved').textContent = `≈ ${fmt(s.savedMiB)} MB · ≈ ${fmt(Math.round(s.savedSeconds / 60))} min`;
    const chart = $('#stats-chart'); chart.replaceChildren();
    const max = Math.max(1, ...s.days.map(d => d.ads + d.trackers));
    for (const d of s.days) {
      const col = el('div', 'x18-bar'); col.title = `${d.day}: ${d.ads + d.trackers}`;
      const stack = el('div', 'x18-bar-stack');
      const ads = el('i', 'ads'); ads.style.height = (d.ads / max * 100) + '%';
      const tr = el('i', 'trackers'); tr.style.height = (d.trackers / max * 100) + '%';
      stack.append(tr, ads);
      const day = new Date(d.day + 'T12:00:00Z');
      col.append(stack, el('span', '', day.toLocaleDateString(window.OrbitI18n?.locale || 'pl-PL', { weekday: 'narrow' })));
      chart.append(col);
    }
    const top = $('#stats-top'); top.replaceChildren();
    $('#stats-top-empty').hidden = s.top.length > 0;
    const best = Math.max(1, ...s.top.map(x => x.count));
    for (const row of s.top) {
      const li = el('li'); const name = el('span', '', row.domain); name.setAttribute('translate', 'no');
      const bar = el('b'); bar.style.width = (row.count / best * 100) + '%';
      li.append(name, el('em', '', fmt(row.count)), bar); top.append(li);
    }
  }

  function render(s) {
    if (!s?.x18) return; state = s;
    const p = page();
    if (p === 'omnibox') omnibox(s.x18.omnibox);
    else if (p === 'qr') qr(s.x18.qr);
    else if (p === 'site-info') site(s.x18.site);
    else if (p === 'stats') stats(s.x18.stats);
  }
  api.onState(render);

  $('#qr-copy')?.addEventListener('click', () => { const url = state?.x18?.qr?.url; if (url) navigator.clipboard?.writeText(url).then(() => { $('#qr-copy').lastChild.textContent = t('Skopiowano'); }).catch(() => act('copy-url')); });
  $('#site-clear')?.addEventListener('click', () => act('site-clear'));
  $('#site-protection')?.addEventListener('click', () => act('protection'));
  let resetArmed = 0;
  $('#stats-reset')?.addEventListener('click', () => {
    const b = $('#stats-reset');
    if (Date.now() - resetArmed < 4000) { resetArmed = 0; b.textContent = t('Wyzeruj statystyki'); act('stats-reset'); return; }
    resetArmed = Date.now(); b.textContent = t('Kliknij ponownie, aby wyzerować');
    setTimeout(() => { if (Date.now() - resetArmed >= 3900) b.textContent = t('Wyzeruj statystyki'); }, 4000);
  });
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && ['qr', 'site-info', 'omnibox'].includes(page())) act('app-close'); });
})();
