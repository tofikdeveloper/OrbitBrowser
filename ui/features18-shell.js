(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const input = $('#address');
  let current, omniOpen = false, omniTimer = 0, blurTimer = 0, typed = '';
  const rect = el => { const r = el.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };

  /* ---------- address bar dropdown ---------- */
  function requestSuggestions() {
    clearTimeout(omniTimer);
    omniTimer = setTimeout(() => {
      if (document.activeElement !== input || input.type === 'password') return;
      const q = input.selectionStart !== input.selectionEnd ? input.value.slice(0, input.selectionStart) : input.value;
      typed = q;
      if (!q.trim()) { if (omniOpen) act('omnibox-close'); return; }
      act('omnibox', { q, rect: rect($('#address-form')) });
    }, 45);
  }
  input.addEventListener('input', requestSuggestions);
  input.addEventListener('keydown', e => {
    if (!omniOpen) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); act('omnibox-move', e.key === 'ArrowDown' ? 1 : -1); }
    else if (e.key === 'Enter' && (current?.x18?.omnibox?.selected ?? -1) >= 0) { e.preventDefault(); e.stopImmediatePropagation(); act('omnibox-pick', -1); }
    else if (e.key === 'Escape') { act('omnibox-close'); }
  }, true);
  input.addEventListener('blur', () => { clearTimeout(blurTimer); blurTimer = setTimeout(() => { if (omniOpen && document.activeElement !== input) act('omnibox-close'); }, 220); });
  input.addEventListener('focus', () => clearTimeout(blurTimer));
  $('#address-form').addEventListener('submit', () => { if (omniOpen) act('omnibox-close'); }, true);
  window.__orbitOmniboxPreview = value => { if (document.activeElement === input && typeof value === 'string') { input.value = value; input.setSelectionRange(value.length, value.length); } };

  /* ---------- buttons ---------- */
  $('#qr-button').addEventListener('click', e => { e.preventDefault(); act('qr', { rect: rect($('#qr-button')) }); });
  $('#address-status').addEventListener('click', () => act('site-info', { rect: rect($('#address-status')) }));
  $('#address-status').setAttribute('role', 'button');
  $('#address-status').tabIndex = 0;
  $('#address-status').addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); act('site-info', { rect: rect($('#address-status')) }); } });
  $('#page-dark').addEventListener('click', () => act('page-dark'));
  $('#rail-media-open').addEventListener('click', () => act('media-open'));
  $('#rail-media-toggle').addEventListener('click', () => act('media-toggle'));
  $('#rail-media-mute').addEventListener('click', () => act('media-mute'));
  $('#rail-media-open').addEventListener('auxclick', e => { if (e.button === 1) act('media-dismiss'); });

  /* ---------- session offer on the new tab ---------- */
  const offer = document.createElement('aside');
  offer.id = 'session-offer18'; offer.hidden = true;
  const offerText = document.createElement('p');
  const restore = document.createElement('button'); restore.className = 'x18-session-primary'; restore.textContent = 'Przywróć karty';
  const fresh = document.createElement('button'); fresh.className = 'x18-session-secondary'; fresh.textContent = 'Nowa sesja';
  restore.addEventListener('click', () => act('session-restore'));
  fresh.addEventListener('click', () => act('session-dismiss'));
  const icon = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', '#i-history'); icon.append(use);
  const actions = document.createElement('div'); actions.append(fresh, restore);
  offer.append(icon, offerText, actions);
  $('#start-page .hero')?.after(offer);

  function render(s) {
    current = s;
    const x = s.x18 || {};
    omniOpen = s.appPanel?.route === 'omnibox';
    const dark = $('#page-dark');
    dark.hidden = !x.darkAvailable;
    dark.setAttribute('aria-pressed', String(Boolean(x.darkActive)));
    dark.classList.toggle('active', Boolean(x.darkActive));
    dark.title = t(x.darkActive ? 'Wyłącz ciemny motyw strony' : 'Ciemny motyw strony');
    $('#qr-button').hidden = !x.darkAvailable;
    const active = s.tabs.find(tab => tab.id === s.activeId);
    $('#address-status').classList.toggle('x18-clickable', /^https?:/.test(active?.url || ''));
    const m = x.media, box = $('#rail-media');
    box.hidden = !m || !s.preferences.sidebarVisible;
    if (m) {
      const mark = $('#rail-media-icon');
      mark.dataset.faviconInternal = 'orbit';
      window.OrbitFavicon?.set(mark, m.url, m.favicon);
      $('#rail-media-open').title = m.title;
      box.classList.toggle('playing', m.playing);
      $('#rail-media-toggle use').setAttribute('href', m.playing ? '#i-pause' : '#i-play');
      $('#rail-media-toggle').title = t(m.playing ? 'Wstrzymaj' : 'Odtwórz');
      $('#rail-media-mute use').setAttribute('href', m.muted ? '#i-mute' : '#i-volume');
      $('#rail-media-mute').title = t(m.muted ? 'Wyłącz wyciszenie' : 'Wycisz kartę');
    }
    offer.hidden = !x.session || active?.url !== 'orbit://newtab';
    if (x.session) offerText.textContent = `${t('Przywrócić karty z poprzedniej sesji?')} (${x.session.count})`;
  }
  api.onState(render);
})();
