// Orbit 0.26 — the Widgets section under Customize (orbit://appearance).
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const page = $('#page-appearance');
  if (!page) return;

  const KINDS = [
    ['clock', '🕒', 'Zegar', 'Godzina i data.'],
    ['weather', '⛅', 'Pogoda', 'Temperatura dla wybranego miasta z Open-Meteo.'],
    ['time', '⏳', 'Czas na stronach', 'Ile czasu spędzasz dziś na stronach.'],
    ['blocked', '🛡️', 'Zablokowane reklamy i trackery', 'Co Orbit zablokował dzisiaj.']
  ];
  const CORNER_NAMES = { tl: 'Lewy górny róg', tr: 'Prawy górny róg', bl: 'Lewy dolny róg', br: 'Prawy dolny róg' };
  let current = null, sig = '', typed = '';

  const section = el('section', 'appearance-section w27-panel'); section.id = 'widgets27-panel';
  section.append(el('h2', '', t('Widżety')));
  section.append(el('p', '', t('Wybierz widżety na stronie nowej karty. Przeciągnij widżet na stronie, aby przenieść go do innego rogu.')));
  const list = el('div'); section.append(list);
  (page.querySelector('.appearance-more') || page.lastElementChild)?.before(section);

  function send(patch) { act('widgets27', patch); }
  function setItem(id, change) {
    const items = current.x27.widgets.items.map(i => i.id === id ? { ...i, ...change } : { ...i });
    current.x27.widgets.items = items; sig = ''; render(current);
    send({ items });
  }

  function cityBox(x) {
    const box = el('div', 'w27-city');
    const city = x.widgets.city;
    if (city) {
      const now = el('small'); now.append(document.createTextNode(t('Miasto: ')));
      const name = el('b', '', city.name + (city.country ? ', ' + city.country : '')); name.dataset.userContent = 'true'; now.append(name);
      box.append(now);
    }
    const form = el('form');
    const input = el('input'); input.type = 'search'; input.placeholder = t('Wpisz miasto'); input.setAttribute('aria-label', t('Miasto dla pogody')); input.maxLength = 80; input.value = typed; input.id = 'w27-city-input';
    input.addEventListener('input', () => { typed = input.value; });
    const go = el('button', 'button secondary', t('Szukaj')); go.type = 'submit';
    form.append(input, go);
    form.addEventListener('submit', e => { e.preventDefault(); typed = input.value; act('weather27-search', input.value); });
    box.append(form);
    const s = x.search;
    if (s?.busy) box.append(el('small', '', t('Szukanie…')));
    else if (s?.failed) box.append(el('small', '', t('Brak połączenia z usługą pogody.')));
    else if (s && s.query && !s.results?.length) box.append(el('small', '', t('Nie znaleziono takiego miejsca.')));
    if (s?.results?.length) {
      const results = el('div', 'w27-results'); results.setAttribute('role', 'list');
      for (const r of s.results) {
        const b = el('button'); b.type = 'button'; b.setAttribute('role', 'listitem');
        const n = el('span', '', r.name); n.dataset.userContent = 'true';
        const where = el('small', '', [r.region, r.country].filter(Boolean).join(', ')); where.dataset.userContent = 'true';
        b.append(n, where);
        b.addEventListener('click', () => { typed = ''; send({ city: { name: r.name, country: r.country, lat: r.lat, lon: r.lon } }); });
        results.append(b);
      }
      box.append(results);
    }
    const units = el('div', 'w27-units'); units.append(document.createTextNode(t('Jednostki')));
    for (const [f, name] of [[false, '°C'], [true, '°F']]) {
      const b = el('button', '', name); b.type = 'button'; b.setAttribute('aria-pressed', String(Boolean(x.widgets.fahrenheit) === f));
      b.addEventListener('click', () => send({ fahrenheit: f }));
      units.append(b);
    }
    box.append(units);
    box.append(el('small', '', t('Do usługi Open-Meteo trafia tylko położenie wybranego miasta.')));
    return box;
  }

  function render(s) {
    current = s;
    const x = s?.x27;
    if (!x?.widgets) return;
    const key = JSON.stringify([x.widgets, x.search, document.documentElement.lang]);
    if (key === sig) return;
    sig = key;
    const focused = document.activeElement?.id;
    list.replaceChildren();
    for (const [id, icon, name, about] of KINDS) {
      const item = x.widgets.items.find(i => i.id === id) || { on: false, corner: 'tl' };
      const row = el('div', 'w27-item'); row.dataset.widget27 = id;
      row.append(el('span', 'w27-item-icon', icon));
      const text = el('div', 'w27-item-text'); text.append(el('b', '', t(name)), el('small', '', t(about))); row.append(text);
      const corners = el('div', 'w27-corners'); corners.setAttribute('role', 'radiogroup'); corners.setAttribute('aria-label', t('Róg strony'));
      corners.setAttribute('aria-disabled', String(!item.on));
      for (const c of ['tl', 'tr', 'bl', 'br']) {
        const b = el('button'); b.type = 'button'; b.dataset.corner = c; b.title = t(CORNER_NAMES[c]); b.setAttribute('aria-label', t(CORNER_NAMES[c]));
        b.setAttribute('aria-pressed', String(item.corner === c));
        b.addEventListener('click', () => setItem(id, { corner: c }));
        corners.append(b);
      }
      row.append(corners);
      const sw = el('button', 'switch'); sw.setAttribute('role', 'switch'); sw.setAttribute('aria-checked', String(item.on)); sw.setAttribute('aria-label', t(name)); sw.append(el('span'));
      sw.addEventListener('click', () => setItem(id, { on: !item.on }));
      row.append(sw);
      list.append(row);
      if (id === 'weather' && item.on) list.append(cityBox(x));
    }
    if (focused === 'w27-city-input') { const i = $('#w27-city-input'); i?.focus(); i?.setSelectionRange(i.value.length, i.value.length); }
  }

  api.onState(render);
})();
