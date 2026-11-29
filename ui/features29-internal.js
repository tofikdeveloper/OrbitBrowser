// Orbit 0.28 — panels: settings rows, memory and CPU of a tab, the verified
// repo.orbit badge, Orbit Wrapped and masked e-mail addresses.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const lang = () => document.documentElement.lang || 'pl';
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.append(u); return s; };
  const page = () => document.body.dataset.page;
  const sig = {};
  const changed = (k, v) => { const n = JSON.stringify([v, lang()]); if (sig[k] === n) return false; sig[k] = n; return true; };
  const num = n => Number(n || 0).toLocaleString(lang());
  const dur = secs => {
    const m = Math.round((secs || 0) / 60);
    if (m < 1) return secs > 0 ? '< 1 min' : '0 min';
    const h = Math.floor(m / 60), r = m % 60;
    return h ? (r ? `${h} h ${r} min` : `${h} h`) : `${m} min`;
  };
  const day = (iso, opts) => { try { return new Date(iso + 'T12:00:00').toLocaleDateString(lang(), opts); } catch { return iso; } };

  /* ---------------- settings ---------------- */
  $('#hw29-restart')?.addEventListener('click', () => act('restart29'));
  function settings(x) {
    const note = $('#hw29-note');
    if (note) note.hidden = x.hardware === x.hardwareRunning;
  }

  /* ---------------- memory and CPU of a tab ---------------- */
  function usage(x) {
    const box = $('#preview-res29');
    if (!box || !changed('usage', x.usage)) return;
    const u = x.usage;
    box.replaceChildren();
    box.hidden = false;
    if (!u) { box.append(el('span', 'res29-wait', t('Sprawdzanie zużycia…'))); return; }
    if (u.asleep) { box.append(el('span', 'res29-wait', t('Karta uśpiona – nie zużywa pamięci.'))); return; }
    const item = (icon, label, value, warn) => { const s = el('span', 'res29-item' + (warn ? ' warn' : '')); s.append(glyph(icon), el('small', '', label), el('b', '', value)); return s; };
    const ram = u.ramMiB >= 0 ? (u.ramMiB >= 1024 ? `${(u.ramMiB / 1024).toLocaleString(lang(), { maximumFractionDigits: 1 })} GB` : `${Math.round(u.ramMiB)} MB`) : '—';
    const cpu = u.cpu == null ? '…' : `${Number(u.cpu).toLocaleString(lang(), { maximumFractionDigits: 1 })}%`;
    box.append(item('ram', t('Pamięć'), ram, u.ramMiB > 1024), item('cpu', t('Procesor'), cpu, u.cpu > 25));
    if (u.shared > 1) box.append(el('em', 'res29-shared', t('Wspólny proces z innymi kartami tej strony: {n}').replace('{n}', u.shared - 1)));
    else if (u.frozen) box.append(el('em', 'res29-shared', t('Zamrożona')));
  }

  /* ---------------- verified repo.orbit ---------------- */
  function verified(x) {
    const box = $('#page-site-info');
    if (!box) return;
    let v = box.querySelector('.v29');
    if (!x.verified) { v?.remove(); box.classList.remove('v29-on'); return; }
    box.classList.add('v29-on');
    if (!v) {
      v = el('div', 'v29'); v.setAttribute('role', 'note');
      const mark = el('span', 'v29-mark'); mark.append(glyph('verified'));
      const text = el('div', 'v29-text');
      text.append(el('b', '', t('Zweryfikowana strona')), el('span', '', t('Ta strona jest oficjalnym repozytorium Orbit - została ona zweryfikowana przez TeamOrbit')));
      v.append(mark, text);
      box.querySelector('.popup-heading')?.after(v);
    }
    $('#site-lock use')?.setAttribute('href', '#i-verified');
    $('#site-lock')?.classList.add('v29-lock');
    const host = $('#site-host'); if (host) host.textContent = 'repo.orbit';
  }

  /* ---------------- menu rows ---------------- */
  function installMenu() {
    const box = $('#browser-menu');
    if (!box || box.querySelector('[data-orbit29]')) return;
    const make = (key, icon, label, url) => { const b = el('button', 'menu-row'); b.dataset.orbit29 = key; b.append(glyph(icon), document.createTextNode(t(label))); b.addEventListener('click', () => act('navigate', url)); return b; };
    const rows = [make('wrapped', 'wrapped29', 'Orbit Wrapped', 'orbit://wrapped'), make('emails', 'mail29', 'Maskowane e-maile', 'orbit://emails')];
    const anchor = box.querySelector('[data-orbit28="achievements"]');
    if (anchor) anchor.after(...rows); else box.append(...rows);
  }
  installMenu();
  const menuBox = $('#browser-menu'); if (menuBox) new MutationObserver(installMenu).observe(menuBox, { childList: true });

  /* ---------------- Orbit Wrapped ---------------- */
  const WP = $('#page-wrapped');
  function stat(label, value, sub, cls) { const c = el('div', 'w29-stat' + (cls ? ' ' + cls : '')); c.append(el('small', '', label), el('b', '', value)); if (sub) c.append(el('span', '', sub)); return c; }
  function persona(hours) {
    const total = hours.reduce((a, b) => a + b, 0);
    if (!total) return null;
    let best = 0; hours.forEach((n, h) => { if (n > hours[best]) best = h; });
    const night = hours.slice(0, 5).reduce((a, b) => a + b, 0) + hours[23];
    if (night / total > 0.25) return [best, '🦉', 'Nocny marek', 'Sporo przeglądasz po północy.'];
    if (best < 10) return [best, '🌅', 'Ranny ptaszek', 'Najwięcej przeglądasz rano.'];
    if (best < 17) return [best, '☀️', 'Dzienny odkrywca', 'Najwięcej przeglądasz w ciągu dnia.'];
    return [best, '🌙', 'Wieczorny surfer', 'Najwięcej przeglądasz wieczorem.'];
  }
  function wrapped(x) {
    const w = x.wrapped;
    if (!WP || !w || !changed('wrapped', w)) return;
    WP.replaceChildren();
    const month = w.period === 'month';
    const head = el('header', 'w29-head');
    const titles = el('div', 'w29-titles');
    titles.append(el('span', 'eyebrow', t('Twoje podsumowanie')), el('h1', '', 'Orbit Wrapped'));
    const range = el('p', 'w29-range', `${day(w.from, { day: 'numeric', month: 'long' })} – ${day(w.to, { day: 'numeric', month: 'long', year: 'numeric' })}`);
    titles.append(range);
    const ctrl = el('div', 'w29-ctrl');
    const seg = el('div', 'w29-seg'); seg.setAttribute('role', 'tablist');
    for (const [key, label] of [['week', 'Tydzień'], ['month', 'Miesiąc']]) {
      const b = el('button', w.period === key ? 'on' : '', t(label)); b.type = 'button'; b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', String(w.period === key));
      b.addEventListener('click', () => act('wrapped29', { period: key })); seg.append(b);
    }
    const prev = el('button', 'icon-button w29-nav'); prev.type = 'button'; prev.append(glyph('arrow')); prev.setAttribute('aria-label', t(month ? 'Poprzedni miesiąc' : 'Poprzedni tydzień')); prev.title = prev.getAttribute('aria-label');
    prev.addEventListener('click', () => act('wrapped29', { offset: w.offset + 1 }));
    prev.disabled = w.offset >= 52 || (w.oldest && w.from <= w.oldest);
    const next = el('button', 'icon-button w29-nav w29-next'); next.type = 'button'; next.append(glyph('arrow')); next.setAttribute('aria-label', t(month ? 'Następny miesiąc' : 'Następny tydzień')); next.title = next.getAttribute('aria-label');
    next.disabled = w.offset <= 0; next.addEventListener('click', () => act('wrapped29', { offset: w.offset - 1 }));
    ctrl.append(prev, seg, next);
    head.append(titles, ctrl);
    WP.append(head);

    if (!w.seconds && !w.pages && !w.ads && !w.trackers) {
      const empty = el('div', 'w29-empty');
      empty.append(el('b', '', t('Jeszcze nic tu nie ma')), el('p', '', t('Przeglądaj strony, a Orbit policzy Twój czas, odkryte strony i zablokowane reklamy. Wszystko zostaje na tym komputerze.')));
      WP.append(empty);
      return;
    }

    const hero = el('section', 'w29-hero');
    const change = w.previousSeconds > 0 ? Math.round((w.seconds - w.previousSeconds) / w.previousSeconds * 100) : null;
    hero.append(el('small', '', t(month ? 'W tym okresie spędziłeś w sieci' : 'W tym tygodniu spędziłeś w sieci')), el('strong', '', dur(w.seconds)));
    if (change !== null) hero.append(el('span', 'w29-change ' + (change > 0 ? 'up' : 'down'), `${change > 0 ? '+' : ''}${change}% ${t(month ? 'względem poprzednich 30 dni' : 'względem poprzedniego tygodnia')}`));
    const avg = w.seconds / Math.max(1, w.days.length);
    hero.append(el('p', '', `${t('Średnio')} ${dur(avg)} ${t('dziennie')}`));
    WP.append(hero);

    const grid = el('section', 'w29-grid');
    grid.append(
      stat(t('Odwiedzone strony'), num(w.pages), `${num(w.sites)} ${t('różnych witryn')}`),
      stat(t('Nowe odkrycia'), num(w.newSites), t('witryn odwiedzonych pierwszy raz')),
      stat(t('Zablokowane reklamy'), num(w.ads), `${num(w.trackers)} ${t('trackerów')}`, 'shield'),
      stat(t('Zaoszczędzony czas'), `≈ ${dur(w.savedSeconds)}`, `${t('i')} ${Number(w.savedMiB).toLocaleString(lang())} MB ${t('danych')}`, 'shield'),
    );
    WP.append(grid);

    const cols = el('section', 'w29-cols');
    const topBox = el('div', 'w29-card');
    topBox.append(el('h2', '', t('Najczęściej odwiedzane')));
    const max = Math.max(1, ...w.top.map(s => s.seconds || s.visits));
    const list = el('ol', 'w29-top');
    w.top.forEach((s, i) => {
      const li = el('li');
      const mark = el('span', 'w29-fav'); window.OrbitFavicon?.set?.(mark, 'https://' + s.host + '/');
      const name = el('span', 'w29-host', s.host); name.setAttribute('translate', 'no');
      const val = el('span', 'w29-val', s.seconds ? dur(s.seconds) : `${num(s.visits)} ${t('wizyt')}`);
      const bar = el('i', 'w29-bar'); bar.style.width = Math.max(4, (s.seconds || s.visits) / max * 100) + '%';
      li.append(el('b', 'w29-rank', String(i + 1)), mark, name, val, bar);
      list.append(li);
    });
    if (!w.top.length) list.append(el('li', 'w29-none', t('Brak danych o czasie na stronach.')));
    topBox.append(list);

    const daysBox = el('div', 'w29-card');
    daysBox.append(el('h2', '', t('Dzień po dniu')));
    const chart = el('div', 'w29-days' + (month ? ' month' : ''));
    const dmax = Math.max(1, ...w.days.map(d => d.seconds));
    for (const d of w.days) {
      const col = el('div', 'w29-day' + (w.busiest?.day === d.day ? ' best' : ''));
      const b = el('i'); b.style.height = Math.max(2, d.seconds / dmax * 100) + '%';
      col.title = `${day(d.day, { weekday: 'long', day: 'numeric', month: 'long' })}: ${dur(d.seconds)}`;
      col.append(b, el('small', '', month ? day(d.day, { day: 'numeric' }) : day(d.day, { weekday: 'short' })));
      chart.append(col);
    }
    daysBox.append(chart);
    if (w.busiest) daysBox.append(el('p', 'w29-note', `${t('Najbardziej aktywny dzień')}: ${day(w.busiest.day, { weekday: 'long', day: 'numeric', month: 'long' })} · ${dur(w.busiest.seconds)}`));
    cols.append(topBox, daysBox);
    WP.append(cols);

    const hours = new Array(24).fill(0);
    for (const ms of w.visitTimes || []) hours[new Date(ms).getHours()]++;
    const who = persona(hours);
    const more = el('section', 'w29-cols');
    const hourBox = el('div', 'w29-card');
    hourBox.append(el('h2', '', t('Twoja pora')));
    if (who) {
      const [best, emoji, name, about] = who;
      const p = el('div', 'w29-persona'); p.append(el('span', 'w29-emoji', emoji));
      const txt = el('div'); txt.append(el('b', '', t(name)), el('span', '', `${t(about)} ${t('Najczęściej około')} ${String(best).padStart(2, '0')}:00.`));
      p.append(txt); hourBox.append(p);
      const hc = el('div', 'w29-hours'); const hmax = Math.max(1, ...hours);
      hours.forEach((n, h) => { const i = el('i', h === best ? 'best' : ''); i.style.height = Math.max(3, n / hmax * 100) + '%'; i.title = `${String(h).padStart(2, '0')}:00 · ${n}`; hc.append(i); });
      hourBox.append(hc, el('div', 'w29-hours-axis', '00   06   12   18   23'));
    } else hourBox.append(el('p', 'w29-note', t('Za mało odwiedzin, aby to ocenić.')));
    const extraBox = el('div', 'w29-card');
    extraBox.append(el('h2', '', t('A do tego')));
    const facts = el('ul', 'w29-facts');
    facts.append(el('li', '', `🖍️ ${t('Zakreślenia')}: ${num(w.highlights)}`));
    facts.append(el('li', '', `🏅 ${t('Nowe osiągnięcia')}: ${num(w.achievements.length)}`));
    extraBox.append(facts);
    if (w.achievements.length) {
      const chips = el('div', 'w29-ach');
      for (const a of w.achievements) { const name = window.Orbit28?.ach?.(a.id)?.[0] || a.id; chips.append(el('span', '', `${a.emoji} ${name}`)); }
      extraBox.append(chips);
    }
    more.append(hourBox, extraBox);
    WP.append(more);
    WP.append(el('p', 'w29-local', t('Wszystko jest liczone lokalnie na tym komputerze. Orbit nigdzie tego nie wysyła. Czas zaoszczędzony to szacunek.')));
  }

  /* ---------------- masked e-mail addresses ---------------- */
  const EP = $('#page-emails');
  const open29 = new Set();
  function emails(x) {
    const e = x.emails;
    if (!EP || !e || !changed('emails', [e, [...open29]])) return;
    const focusId = document.activeElement?.id;
    const typed = $('#e29-base')?.value;
    EP.replaceChildren();
    const head = el('div', 'page-heading');
    const h = el('div'); h.append(el('span', 'eyebrow', t('Prywatność')), el('h1', '', t('Maskowane e-maile')));
    head.append(h);
    EP.append(head, el('p', 'page-lead', t('Nie podawaj prawdziwego adresu każdej stronie. Przy rejestracji kliknij ikonę koperty w polu e-mail.')));

    const base = el('section', 'settings-card e29-card');
    base.append(el('h2', '', t('Alias Twojego adresu')), el('p', '', t('Orbit dopisze nazwę strony do Twojego adresu, np. jan+allegro@gmail.com. Poczta trafia do Ciebie, a gdy dostaniesz spam, od razu widać, kto przekazał adres dalej.')));
    const form = el('form', 'inline-form e29-form');
    const input = el('input'); input.id = 'e29-base'; input.type = 'email'; input.spellcheck = false; input.autocomplete = 'email';
    input.placeholder = e.suggested || 'jan@gmail.com'; input.value = typed ?? e.base ?? ''; input.setAttribute('aria-label', t('Twój adres e-mail'));
    const save = el('button', 'button secondary', t('Zapisz')); save.type = 'submit';
    form.append(input, save);
    form.addEventListener('submit', ev => { ev.preventDefault(); act('emails29-base', input.value.trim()); input.blur(); });
    base.append(form, el('p', 'section-note', t('Działa z Gmail, Outlook, iCloud, Proton, Fastmail i Tuta. Adres zostaje w Orbit.')));
    if (!e.base && e.suggested) base.append(el('p', 'section-note', `${t('Używany jest adres z autouzupełniania')}: ${e.suggested}`));
    EP.append(base);

    const temp = el('section', 'settings-card e29-card');
    const th = el('div', 'e29-row-head');
    th.append(el('h2', '', t('Adresy jednorazowe')));
    const refresh = el('button', 'button secondary', e.busy ? t('Sprawdzanie…') : t('Sprawdź pocztę')); refresh.type = 'button'; refresh.disabled = !!e.busy || !e.inboxes.length;
    refresh.addEventListener('click', () => act('emails29-refresh'));
    th.append(refresh);
    temp.append(th, el('p', '', t('Nowa skrzynka w usłudze mail.tm, niepowiązana z Tobą. Orbit łączy się z mail.tm tylko wtedy, gdy wybierzesz adres jednorazowy albo sprawdzasz tu pocztę.')));
    if (e.error) temp.append(el('p', 'e29-error', t(e.error)));
    if (!e.inboxes.length) temp.append(el('p', 'e29-none', t('Nie masz jeszcze adresów jednorazowych.')));
    for (const box of e.inboxes) {
      const row = el('div', 'e29-inbox');
      const top = el('div', 'e29-line');
      const addr = el('b', '', box.address); addr.setAttribute('translate', 'no');
      const meta = el('span', '', `${box.host || ''} · ${new Date(box.at).toLocaleDateString(lang())}`);
      const forget = el('button', 'text-button', t('Usuń z listy')); forget.type = 'button'; forget.addEventListener('click', () => act('emails29-forget', box.address));
      top.append(glyph('mail29'), addr, meta, forget);
      row.append(top);
      const msgs = e.messages?.[box.address];
      if (msgs) {
        if (!msgs.length) row.append(el('p', 'e29-none', t('Brak wiadomości.')));
        for (const m of msgs) {
          const item = el('div', 'e29-msg' + (open29.has(m.id) ? ' open' : ''));
          const b = el('button', 'e29-msg-head'); b.type = 'button';
          b.append(el('b', '', m.subject || t('(bez tematu)')), el('span', '', `${m.name || m.from} · ${m.at ? new Date(m.at).toLocaleString(lang(), { dateStyle: 'short', timeStyle: 'short' }) : ''}`));
          b.addEventListener('click', () => { if (open29.has(m.id)) open29.delete(m.id); else open29.add(m.id); sig.emails = ''; emails(x); });
          item.append(b);
          if (open29.has(m.id)) { const body = el('pre', 'e29-text', m.text || ''); body.dataset.userContent = 'true'; item.append(body); }
          row.append(item);
        }
      }
      temp.append(row);
    }
    EP.append(temp);

    const used = el('section', 'settings-card e29-card');
    used.append(el('h2', '', t('Użyte adresy')));
    if (!e.aliases.length) used.append(el('p', 'e29-none', t('Tu pojawią się adresy użyte na stronach.')));
    const list = el('div', 'e29-list');
    for (const a of e.aliases.slice(0, 200)) {
      const r = el('div', 'e29-line');
      const addr = el('b', '', a.address); addr.setAttribute('translate', 'no');
      r.append(el('span', 'e29-kind ' + a.kind, a.kind === 'temp' ? t('jednorazowy') : t('alias')), addr, el('span', '', `${a.host} · ${new Date(a.at).toLocaleDateString(lang())}`));
      const forget = el('button', 'text-button', t('Usuń z listy')); forget.type = 'button'; forget.addEventListener('click', () => act('emails29-forget', a.address));
      r.append(forget);
      list.append(r);
    }
    used.append(list);
    EP.append(used);
    if (focusId === 'e29-base') $('#e29-base')?.focus();
  }

  let refreshed = false;
  function render(s) {
    const x = s?.x29;
    if (!x) return;
    try {
      const p = page();
      if (p === 'settings') settings(x);
      if (p === 'tab-preview') usage(x);
      if (p === 'site-info') verified(x);
      if (p === 'wrapped') wrapped(x);
      if (p === 'emails') { emails(x); if (!refreshed && x.emails?.inboxes?.length) { refreshed = true; act('emails29-refresh'); } }
    } catch (e) { console.error('features29', e); }
  }
  const route = window.__orbitRoute;
  if (typeof route === 'function') window.__orbitRoute = (...args) => { for (const k in sig) sig[k] = ''; const r = route(...args); if (args[3]) render(args[3]); return r; };
  api.onState(render);
})();
