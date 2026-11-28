// Orbit 0.27 — panels: quick answer rows, the volume mixer, saved highlights,
// achievements and the privacy grade in the protection popup.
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
  const O = window.Orbit28;
  const sig = {};
  const changed = (k, v) => { const n = JSON.stringify([v, document.documentElement.lang]); if (sig[k] === n) return false; sig[k] = n; return true; };

  /* ---------------- quick answer row ---------------- */
  const ICON = { calc: '🧮', percent: '％', unit: '📏', currency: '💱', time: '🕒' };
  function zoneTime(zone) {
    const now = new Date();
    const time = new Intl.DateTimeFormat(locale(), { timeZone: zone, hour: '2-digit', minute: '2-digit' }).format(now);
    const day = new Intl.DateTimeFormat(locale(), { timeZone: zone, weekday: 'long', day: 'numeric', month: 'long' }).format(now);
    const part = tz => { const p = new Intl.DateTimeFormat('en-US', { timeZone: tz, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' }).formatToParts(now).reduce((a, x) => (a[x.type] = x.value, a), {}); return Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute); };
    const diff = Math.round((part(zone) - part(Intl.DateTimeFormat().resolvedOptions().timeZone)) / 60000);
    const h = Math.trunc(diff / 60), m = Math.abs(diff % 60);
    const rel = diff === 0 ? t('tak jak u Ciebie') : `${diff > 0 ? '+' : '−'}${Math.abs(h)}${m ? ':' + String(m).padStart(2, '0') : ''} h ${t('względem Ciebie')}`;
    return { time, sub: `${day} · ${rel}` };
  }
  window.__orbitAnswer28 = (item, i) => {
    const row = el('div', 'x18-omni-row a28-row'); row.setAttribute('role', 'option'); row.dataset.index = i; row.dataset.answer = item.type;
    const mark = el('span', 'x18-omni-icon a28-icon', ICON[item.type] || '='); mark.setAttribute('aria-hidden', 'true');
    const text = el('span', 'x18-omni-text a28-text');
    let title = item.title, sub = item.detail;
    if (item.type === 'time') { try { const z = zoneTime(item.zone); title = `${z.time} · ${item.city}`; sub = z.sub; } catch { title = item.city; } }
    else if (item.type === 'currency' && item.failed) { title = t('Nie udało się pobrać kursów walut.'); }
    else if (item.type === 'currency' && item.pending !== undefined && !item.date) { title = t('Pobieranie kursu…'); }
    else if (item.type === 'currency' && item.date) sub = `${item.detail} · ${t('kurs EBC z')} ${item.date}`;
    const big = el('span', 'x18-omni-title a28-title', title); big.setAttribute('translate', 'no');
    const small = el('span', 'x18-omni-url a28-detail', sub || ''); small.setAttribute('translate', 'no');
    text.append(small, big);
    const badge = el('span', 'x18-omni-kind', item.copy ? t('Kopiuj') : t('Odpowiedź'));
    row.append(mark, text, badge);
    return row;
  };

  /* ---------------- volume mixer ---------------- */
  const mixer = $('#page-mixer');
  function renderMixer(x) {
    if (!mixer || !changed('mixer', x.audio)) return;
    if (document.activeElement?.type === 'range' && mixer.contains(document.activeElement)) { sig.mixer = ''; return; }
    mixer.replaceChildren();
    const head = el('div', 'm28-head');
    head.append(glyph('volume'), el('h1', '', t('Mikser dźwięku')));
    mixer.append(head);
    if (!x.audio.length) { mixer.append(el('p', 'm28-empty', t('Żadna karta nie odtwarza teraz dźwięku.'))); return; }
    const list = el('div', 'm28-list');
    for (const tab of x.audio) {
      const row = el('div', 'm28-row' + (tab.playing ? ' playing' : '')); row.dataset.tab = tab.id;
      const top = el('button', 'm28-tab'); top.type = 'button';
      const fav = el('span', 'm28-fav'); window.OrbitFavicon?.set(fav, tab.url);
      const name = el('span', 'm28-title', tab.title || tab.url || t('Karta')); name.dataset.userContent = 'true';
      const eq = el('span', 'm28-eq'); eq.append(el('i'), el('i'), el('i')); eq.setAttribute('aria-hidden', 'true');
      top.append(fav, name, eq);
      top.addEventListener('click', () => act('mixer28-select', tab.id));
      const line = el('div', 'm28-line');
      const mute = el('button', 'icon-button m28-mute'); mute.type = 'button'; mute.append(glyph(tab.muted ? 'mute' : 'volume'));
      mute.setAttribute('aria-pressed', String(tab.muted)); mute.setAttribute('aria-label', t(tab.muted ? 'Włącz dźwięk karty' : 'Wycisz kartę')); mute.title = mute.getAttribute('aria-label');
      mute.addEventListener('click', () => act('mixer28-mute', tab.id));
      const range = el('input', 'm28-range'); range.type = 'range'; range.min = 0; range.max = 100; range.step = 1; range.value = tab.volume;
      range.setAttribute('aria-label', `${t('Głośność')}: ${tab.title || ''}`);
      const val = el('output', 'm28-val', `${tab.volume}%`);
      const paint = () => range.style.setProperty('--v', range.value + '%');
      paint();
      let timer = 0;
      range.addEventListener('input', () => { val.textContent = range.value + '%'; paint(); clearTimeout(timer); timer = setTimeout(() => act('volume28', { id: tab.id, volume: Number(range.value) }), 40); });
      range.addEventListener('change', () => { clearTimeout(timer); act('volume28', { id: tab.id, volume: Number(range.value) }); });
      line.append(mute, range, val);
      row.append(top, line);
      list.append(row);
    }
    mixer.append(list);
    mixer.append(el('p', 'm28-note', t('Głośność dotyczy tylko tej karty i obowiązuje do jej zamknięcia.')));
  }

  /* ---------------- highlights ---------------- */
  const hl = $('#page-highlights');
  let query = '';
  function renderHighlights(x) {
    if (!hl || !x.highlights) return;
    if (!changed('hl', [x.highlights, query])) return;
    const focused = document.activeElement?.id === 'h28-search';
    hl.replaceChildren();
    const head = el('div', 'n19-head');
    head.append(el('h1', '', t('Zakreślenia')), el('span', 'n19-count', String(x.highlights.length)));
    hl.append(head);
    const search = el('label', 'n19-search'); search.append(glyph('search'));
    const input = el('input'); input.id = 'h28-search'; input.type = 'search'; input.placeholder = t('Szukaj w zakreśleniach'); input.autocomplete = 'off'; input.value = query;
    input.addEventListener('input', () => { query = input.value; sig.hl = ''; renderHighlights(current.x28); });
    search.append(input); hl.append(search);
    if (focused) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
    if (!x.highlights.length) {
      const empty = el('div', 'n19-empty h28-empty'); empty.append(glyph('edit'), el('b', '', t('Brak zakreśleń')), el('span', '', t('Zaznacz tekst na dowolnej stronie i wybierz kolor, aby go zakreślić. Zakreślenie wróci, gdy otworzysz stronę ponownie.')));
      hl.append(empty); return;
    }
    const q = query.trim().toLowerCase();
    const items = x.highlights.filter(h => !q || [h.text, h.title, h.host].some(s => (s || '').toLowerCase().includes(q)));
    if (!items.length) { hl.append(el('p', 'n19-nothing', t('Nic nie znaleziono.'))); return; }
    const groups = new Map();
    for (const h of items) { if (!groups.has(h.url)) groups.set(h.url, []); groups.get(h.url).push(h); }
    const list = el('div', 'h28-list');
    for (const [url, marks] of groups) {
      const group = el('section', 'h28-group');
      const link = el('button', 'h28-page'); link.type = 'button';
      const fav = el('span', 'h28-fav'); window.OrbitFavicon?.set(fav, url);
      const name = el('span', 'h28-page-title', marks[0].title || marks[0].host); name.dataset.userContent = 'true';
      const host = el('small', '', marks[0].host); host.dataset.userContent = 'true';
      const text = el('span', 'h28-page-text'); text.append(name, host);
      link.append(fav, text, glyph('external'));
      link.title = t('Otwórz stronę');
      link.addEventListener('click', () => act('highlight28-open', url));
      group.append(link);
      for (const h of marks) {
        const row = el('div', 'h28-item'); row.dataset.color = h.color; row.dataset.id = h.id;
        const quote = el('blockquote', '', h.text); quote.dataset.userContent = 'true';
        const meta = el('div', 'h28-meta');
        meta.append(el('time', '', new Date(h.at).toLocaleDateString(locale(), { day: 'numeric', month: 'short', year: 'numeric' })));
        const copy = el('button', 'icon-button h28-btn'); copy.type = 'button'; copy.append(glyph('copy')); copy.title = t('Kopiuj'); copy.setAttribute('aria-label', t('Kopiuj'));
        copy.addEventListener('click', () => { navigator.clipboard?.writeText(h.text).catch(() => {}); copy.classList.add('done'); setTimeout(() => copy.classList.remove('done'), 900); });
        const del = el('button', 'icon-button h28-btn'); del.type = 'button'; del.append(glyph('trash')); del.title = t('Usuń zakreślenie'); del.setAttribute('aria-label', t('Usuń zakreślenie'));
        del.addEventListener('click', () => act('highlight28-delete', h.id));
        meta.append(copy, del);
        row.append(quote, meta);
        group.append(row);
      }
      list.append(group);
    }
    hl.append(list);
  }

  /* ---------------- achievements ---------------- */
  const ach = $('#page-achievements');
  const fmt = n => Number(n || 0).toLocaleString(locale());
  function renderAchievements(x) {
    if (!ach || !x.achievements || !changed('ach', x.achievements)) return;
    const a = x.achievements;
    ach.replaceChildren();
    const head = el('div', 'page-heading a28-head');
    const left = el('div'); left.append(el('h1', '', t('Osiągnięcia')), el('p', 'page-lead', t('Odznaki za to, jak korzystasz z Orbit. Wszystko liczy się tylko na tym komputerze.')));
    const score = el('div', 'a28-score');
    const ring = el('div', 'a28-ring'); ring.style.setProperty('--p', Math.round(a.unlocked / a.total * 100) + '%');
    ring.append(el('b', '', `${a.unlocked}`), el('small', '', `/ ${a.total}`));
    score.append(ring);
    head.append(left, score);
    ach.append(head);
    const grid = el('div', 'a28-grid');
    const sorted = [...a.items].sort((p, q) => (q.at ? 1 : 0) - (p.at ? 1 : 0) || (q.value / q.goal) - (p.value / p.goal));
    for (const it of sorted) {
      const [name, about] = O.ach(it.id);
      const card = el('article', 'a28-card' + (it.at ? ' won' : '')); card.dataset.ach = it.id;
      const badge = el('span', 'a28-badge', it.emoji);
      const body = el('div', 'a28-body');
      body.append(el('h3', '', name), el('p', '', about));
      if (it.at) body.append(el('small', 'a28-when', `${t('Zdobyte')} ${new Date(it.at).toLocaleDateString(locale(), { day: 'numeric', month: 'long', year: 'numeric' })}`));
      else {
        const bar = el('div', 'a28-bar'); const fill = el('i'); fill.style.width = Math.min(100, it.value / it.goal * 100) + '%'; bar.append(fill);
        body.append(bar, el('small', 'a28-when', `${fmt(it.value)} / ${fmt(it.goal)}`));
      }
      card.append(badge, body);
      grid.append(card);
    }
    ach.append(grid);
  }

  /* ---------------- privacy grade in the protection popup ---------------- */
  function renderGrade(x) {
    const box = $('#page-protection');
    if (!box) return;
    let g28 = $('#grade28');
    if (!g28) { g28 = el('div', 'g28'); g28.id = 'grade28'; box.querySelector('.protection-heading')?.after(g28); }
    if (!changed('grade', x.grade)) return;
    g28.replaceChildren();
    const g = x.grade;
    g28.hidden = !g;
    if (!g) return;
    g28.style.setProperty('--g', O.gradeColor(g.letter));
    const letter = el('span', 'g28-letter', g.letter); letter.setAttribute('aria-hidden', 'true');
    const text = el('div', 'g28-text');
    text.append(el('b', '', `${t('Ocena prywatności')}: ${g.letter}`), el('span', '', O.gradeText(g.letter)));
    const meter = el('div', 'g28-meter'); const fill = el('i'); fill.style.width = g.score + '%'; meter.append(fill);
    text.append(meter);
    g28.append(letter, text);
    const list = el('ul', 'g28-reasons');
    if (!g.reasons.length) list.append(el('li', 'ok', t('Strona nie próbowała Cię śledzić.')));
    for (const r of g.reasons) { const li = el('li', '', O.reason(r)); li.append(el('em', '', `−${r.minus}`)); list.append(li); }
    g28.append(list);
    if (g.reasons.some(r => r.key === 'trackers' || r.key === 'ads') && !g.paused) g28.append(el('p', 'g28-note', t('Orbit zablokował reklamy i trackery — ocena pokazuje, czego próbowała strona.')));
  }

  /* ---------------- achievement toast ---------------- */
  const toastBox = $('#page-achievement-toast');
  function renderToast(x) {
    if (!toastBox || !changed('toast', x.toast)) return;
    toastBox.replaceChildren();
    const tt = x.toast;
    if (!tt?.id) return;
    const [name, about] = O.ach(tt.id);
    const card = el('div', 't28'); card.setAttribute('role', 'button'); card.tabIndex = 0;
    card.setAttribute('aria-label', `${t('Nowe osiągnięcie')}: ${name}`);
    const text = el('div', 't28-text');
    text.append(el('small', '', tt.more ? `${t('Nowe osiągnięcie')} (+${tt.more})` : t('Nowe osiągnięcie')), el('b', '', name), el('span', '', about));
    const close = el('button', 'icon-button t28-close'); close.type = 'button'; close.append(glyph('close'));
    close.setAttribute('aria-label', t('Zamknij')); close.title = t('Zamknij');
    close.addEventListener('click', e => { e.stopPropagation(); act('achievements28-seen'); });
    card.append(el('span', 't28-icon', tt.emoji), text, close);
    card.addEventListener('click', () => act('achievements28-open'));
    card.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); act('achievements28-open'); } });
    toastBox.append(card);
  }

  /* ---------------- menu rows ---------------- */
  function installMenu() {
    const box = $('#browser-menu');
    if (!box || box.querySelector('[data-orbit28]')) return;
    const make = (key, icon, label, url) => { const b = el('button', 'menu-row'); b.dataset.orbit28 = key; b.append(glyph(icon), document.createTextNode(t(label))); b.addEventListener('click', () => act('navigate', url)); return b; };
    const anchor = box.querySelector('[data-orbit26="phone"]') || box.querySelector('[data-orbit19="tab-search"]');
    const rows = [make('highlights', 'edit', 'Zakreślenia', 'orbit://highlights'), make('achievements', 'sparkle', 'Osiągnięcia', 'orbit://achievements')];
    if (anchor) anchor.before(...rows); else box.append(...rows);
  }
  installMenu();
  const menuBox = $('#browser-menu'); if (menuBox) new MutationObserver(installMenu).observe(menuBox, { childList: true });

  let current = null;
  function render(s) {
    current = s;
    const x = s?.x28;
    if (!x) return;
    try {
      const p = page();
      if (p === 'mixer') renderMixer(x);
      if (p === 'highlights') renderHighlights(x);
      if (p === 'achievements') renderAchievements(x);
      if (p === 'protection') renderGrade(x);
      if (p === 'achievement-toast') renderToast(x);
    } catch (e) { console.error('features28', e); }
  }
  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { for (const k in sig) sig[k] = ''; const r = route(...args); if (args[3]) render(args[3]); return r; };
  api.onState(render);
})();
