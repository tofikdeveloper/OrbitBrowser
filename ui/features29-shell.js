// Orbit 0.28 — the toolbar and the page area: Orbit's own error pages,
// reading time in the address bar and the verified repo.orbit badge.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const fill = (s, v) => t(s).replace(/\{(\w+)\}/g, (_, k) => v[k] ?? '');
  const SVG = {
    offline: '<path d="M2 8.8a15 15 0 0 1 20 0M5.2 12.3a10 10 0 0 1 13.6 0M8.6 15.6a5 5 0 0 1 6.8 0"/><circle cx="12" cy="19" r="1.1"/><path d="M3 3l18 18"/>',
    dns: '<circle cx="11" cy="11" r="7"/><path d="m20.5 20.5-4.5-4.5M8.6 8.6l4.8 4.8M13.4 8.6l-4.8 4.8"/>',
    timeout: '<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.6 1.8M9.5 2.5h5M19 5.5l1.5 1.5"/>',
    link: '<path d="M9.5 14.5 8 16a3.5 3.5 0 0 1-5-5l2.5-2.5M14.5 9.5 16 8a3.5 3.5 0 0 1 5 5l-2.5 2.5M7 7 5 5M17 17l2 2M12 3.5v2.5M20.5 12H18"/>',
    shield: '<path d="M12 3 4.5 6v5.6c0 4.6 3.2 7.9 7.5 9.4 4.3-1.5 7.5-4.8 7.5-9.4V6Z"/><path d="M12 8.5v4.5"/><circle cx="12" cy="16.3" r=".9"/>',
    warn: '<path d="M10.3 4.3 2.6 18a2 2 0 0 0 1.7 3h15.4a2 2 0 0 0 1.7-3L13.7 4.3a2 2 0 0 0-3.4 0Z"/><path d="M12 9.5V14"/><circle cx="12" cy="17.3" r=".9"/>',
    page: '<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4M9.5 12.5l5 5M14.5 12.5l-5 5"/>',
    lock: '<rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
  };
  const KINDS = {
    offline: { icon: 'offline', title: 'Brak połączenia z internetem', text: 'Orbit nie może połączyć się z siecią.', tips: ['Sprawdź kabel sieciowy, modem lub router.', 'Połącz się ponownie z Wi-Fi.', 'Wyłącz tryb samolotowy, jeśli jest włączony.'] },
    dns: { icon: 'dns', title: 'Nie można znaleźć tej strony', text: 'Nie udało się znaleźć serwera {host}.', tips: ['Sprawdź, czy w adresie nie ma literówki.', 'Jeśli adres jest dobry, strona mogła przestać działać.'], search: true },
    timeout: { icon: 'timeout', title: 'Strona nie odpowiada', text: '{host} odpowiada zbyt długo.', tips: ['Spróbuj ponownie za chwilę.', 'Strona może być przeciążona albo wyłączona.'] },
    unreachable: { icon: 'link', title: 'Nie można połączyć się ze stroną', text: 'Serwer {host} jest nieosiągalny.', tips: ['Sprawdź połączenie z internetem.', 'Jeśli używasz VPN lub proxy, sprawdź ich ustawienia.'] },
    refused: { icon: 'link', title: 'Nie można połączyć się ze stroną', text: '{host} odmówił połączenia.', tips: ['Strona może być chwilowo wyłączona.', 'Jeśli używasz VPN, zapory lub proxy, sprawdź ich ustawienia.'] },
    reset: { icon: 'link', title: 'Połączenie zostało przerwane', text: 'Połączenie z {host} zostało nagle zerwane.', tips: ['Spróbuj ponownie.', 'Sprawdź połączenie z internetem.'] },
    bad: { icon: 'page', title: 'Ta strona nie działa', text: '{host} wysłał nieprawidłową odpowiedź.', tips: ['Spróbuj ponownie za chwilę.'] },
    redirect: { icon: 'page', title: 'Ta strona przekierowuje zbyt wiele razy', text: '{host} przekierowuje w kółko.', tips: ['Usuń ciasteczka tej strony w ustawieniach witryny i spróbuj ponownie.'] },
    auth: { icon: 'lock', title: 'Ta strona wymaga logowania', text: 'Nie udało się zalogować do {host}.', tips: ['Sprawdź nazwę użytkownika i hasło.'] },
    cert: { icon: 'shield', danger: true, title: 'Połączenie nie jest prywatne', text: 'Ktoś może próbować wykraść Twoje dane z {host}, na przykład hasła, wiadomości lub dane kart.' },
    phish: { icon: 'warn', danger: true, title: 'Ta strona może być niebezpieczna', text: 'Adres {host} wygląda podobnie do {real}. Takie strony często podszywają się pod znane serwisy, aby wyłudzić hasła lub pieniądze.' },
    generic: { icon: 'page', title: 'Nie można otworzyć tej strony', text: 'Coś poszło nie tak podczas wczytywania {host}.', tips: ['Spróbuj ponownie.'] },
  };
  const CERT = { 1: 'Certyfikat tej strony należy do innego adresu.', 2: 'Certyfikat tej strony wygasł albo zegar komputera jest źle ustawiony.', 3: 'Certyfikat klienta zawiera błędy.', 4: 'Certyfikat tej strony został unieważniony.', 5: 'Certyfikat tej strony jest nieprawidłowy.' };

  const page = $('#error-page');
  const symbol = $('#error-symbol29'), title = $('#error-title29'), message = $('#error-message'), tips = $('#error-tips29'), actions = $('#error-actions29'), more = $('#error-more29'), code = $('#error-code29');
  const retry = $('#retry'), home = $('#error-home');
  const extra = el('div', 'e29-extra');
  actions?.append(extra);
  let lastSig = '';

  function button(label, cls, fn) { const b = el('button', cls, label); b.type = 'button'; b.addEventListener('click', fn); return b; }

  window.__orbitError29 = (tab, s) => {
    if (!page) return;
    const e = s.x29?.error || {};
    let kind = e.kind || 'generic';
    if (!navigator.onLine && ['dns', 'unreachable', 'timeout', 'generic', 'refused', 'reset'].includes(kind)) kind = 'offline';
    const k = KINDS[kind] || KINDS.generic;
    let host = e.host || ''; if (!host) { try { host = new URL(tab.url).hostname; } catch {} }
    const sig = JSON.stringify([kind, host, e.real, e.status, tab.url, document.documentElement.lang]);
    if (sig === lastSig || !tab.error) { if (!tab.error) lastSig = ''; return; }
    lastSig = sig;
    const v = { host: host || t('tej strony'), real: e.real || '' };
    page.dataset.kind29 = kind;
    page.classList.toggle('e29-danger', !!k.danger);
    if (symbol) symbol.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${SVG[k.icon] || SVG.page}</svg>`;
    if (title) title.textContent = t(k.title);
    if (message) message.textContent = fill(k.text, v);
    tips.replaceChildren(); tips.hidden = true;
    if (kind === 'cert' && CERT[e.status]) { tips.append(el('li', '', t(CERT[e.status]))); tips.hidden = false; }
    for (const tip of k.tips || []) { tips.append(el('li', '', t(tip))); tips.hidden = false; }
    extra.replaceChildren(); more.replaceChildren(); more.hidden = true;
    code.textContent = e.code || (kind === 'phish' ? 'ORBIT_LOOKALIKE_SITE' : kind === 'offline' ? 'ERR_INTERNET_DISCONNECTED' : '');
    const plain = !k.danger;
    retry.hidden = !plain; home.hidden = !plain;
    if (k.search && host) extra.append(button(t('Wyszukaj w sieci'), 'e29-secondary', () => act('navigate', host.replace(/^www\./, ''))));
    if (kind === 'phish') {
      extra.append(button(fill('Przejdź do {real}', v), 'e29-primary', () => act('error29-real')), button(t('Wróć'), 'e29-secondary', () => act('error29-back')));
    } else if (kind === 'cert') {
      extra.append(button(t('Wróć w bezpieczne miejsce'), 'e29-primary', () => act('error29-back')));
    }
    if (k.danger) {
      const details = button(t('Szczegóły'), 'e29-link', () => { more.hidden = !more.hidden; details.textContent = more.hidden ? t('Szczegóły') : t('Ukryj szczegóły'); });
      extra.append(details);
      const note = kind === 'phish'
        ? fill('Orbit porównuje adresy stron ze znanymi serwisami. {host} nie należy do {real}, choć jego nazwa jest bardzo podobna.', v)
        : fill('Serwer {host} nie potwierdził swojej tożsamości. Jeśli otworzysz stronę, Orbit nie ochroni wpisywanych danych.', v);
      more.append(el('p', '', note), button(kind === 'phish' ? fill('Wiem, co robię – otwórz {host}', v) : fill('Przejdź do {host} (niebezpieczne)', v), 'e29-danger-link', () => act('error29-continue')));
    }
  };
  addEventListener('online', () => { if (page?.dataset.kind29 === 'offline' && !page.hidden) $('#retry')?.click(); });
  addEventListener('offline', () => { lastSig = ''; });

  /* ---------------- reading time in the address bar ---------------- */
  const qr = $('#qr-button');
  const chip = el('span', 'read29'); chip.id = 'read29'; chip.hidden = true;
  chip.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5.5C6.5 4.5 9.5 4.6 12 6c2.5-1.4 5.5-1.5 8-.5v13c-2.5-1-5.5-.9-8 .5-2.5-1.4-5.5-1.5-8-.5Z"/><path d="M12 6v13"/></svg><span></span>';
  qr?.before(chip);

  let state = null;
  function render(s) {
    state = s;
    const x = s?.x29;
    if (!x) return;
    const r = x.reading;
    const focused = document.activeElement === $('#address');
    chip.hidden = !r || !x.readingTime || focused;
    if (r) {
      chip.querySelector('span').textContent = `${r.left > 0 && r.progress > 0.04 ? Math.max(1, r.left) : r.minutes} min`;
      const label = r.progress > 0.04 && r.progress < 0.98 ? `${t('Czas czytania')}: ${r.minutes} min · ${t('zostało')} ${Math.max(1, r.left)} min` : `${t('Czas czytania')}: ${r.minutes} min · ${r.words.toLocaleString(document.documentElement.lang || 'pl')} ${t('słów')}`;
      chip.title = label; chip.setAttribute('aria-label', label);
      chip.classList.toggle('done', r.progress >= 0.98);
    }
    const status = $('#address-status');
    status?.classList.toggle('verified29', !!x.verified);
  }
  $('#address')?.addEventListener('focus', () => { chip.hidden = true; });
  $('#address')?.addEventListener('blur', () => setTimeout(() => state && render(state), 0));
  api.onState(render);
})();
