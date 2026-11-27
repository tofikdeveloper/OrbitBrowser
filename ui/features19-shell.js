(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const svg = (name, cls) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.append(u); if (cls) s.setAttribute('class', cls); return s; };
  const button = (id, icon, title, onclick, cls = 'icon-button') => { const b = document.createElement('button'); b.id = id; b.className = cls; b.title = title; b.setAttribute('aria-label', title); b.append(svg(icon)); b.addEventListener('click', onclick); return b; };
  let current;

  /* ---------- tab search button ---------- */
  const search = button('tab-search-button', 'tabs', 'Szukaj w kartach (Ctrl+Shift+A)', () => act('tab-search'));
  $('#new-tab')?.after(search);

  /* ---------- media widget: previous / next ---------- */
  const prev = button('rail-media-prev', 'prev', 'Poprzedni utwór', () => act('media-prev'), 'rail-media-btn');
  const next = button('rail-media-next', 'next', 'Następny utwór', () => act('media-next'), 'rail-media-btn');
  $('#rail-media-toggle')?.before(prev);
  $('#rail-media-toggle')?.after(next);

  /* ---------- address bar context menu ---------- */
  const input = $('#address');
  input?.addEventListener('contextmenu', e => {
    e.preventDefault();
    const selection = input.value.slice(input.selectionStart, input.selectionEnd);
    act('address-menu', { at: [e.clientX, e.clientY], selection });
  });
  window.__orbitAddress19 = (command, text) => {
    if (!input) return;
    input.focus();
    if (command === 'delete') { input.setRangeText('', input.selectionStart, input.selectionEnd, 'end'); input.dispatchEvent(new Event('input', { bubbles: true })); }
    else if (command === 'insert' && text) { input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end'); input.dispatchEvent(new Event('input', { bubbles: true })); }
    else if (command === 'select') input.select();
  };

  /* ---------- Orbit Known: ready-made prompts typed into the chat ---------- */
  const PROMPTS = {
    summary: ['Podsumuj', 'Podsumuj tę stronę w kilku zwięzłych punktach.'],
    points: ['Najważniejsze', 'Wypisz najważniejsze informacje i wnioski z tej strony.'],
    explain: ['Wyjaśnij prościej', 'Wyjaśnij treść tej strony prostym językiem, jak dla początkującego.'],
    translate: ['Przetłumacz', 'Przetłumacz treść tej strony na język polski. Zachowaj układ akapitów.'],
    ask: ['', 'Przeczytaj treść tej strony. Za chwilę zadam pytanie na jej temat.']
  };
  let pendingPrompt = null, promptSignature = '';
  const footer = document.querySelector('#known-drawer .known-context');
  if (footer) {
    const chips = document.createElement('div'); chips.className = 'known-chips'; chips.id = 'known-chips';
    for (const [kind, [label]] of Object.entries(PROMPTS)) {
      if (!label) continue;
      const chip = document.createElement('button'); chip.className = 'known-chip'; chip.dataset.knownPrompt = kind;
      if (kind === 'summary') chip.append(svg('sparkle'));
      chip.append(document.createTextNode(label));
      chip.addEventListener('click', () => usePrompt(kind));
      chips.append(chip);
    }
    footer.prepend(chips);
    $('#known-attach')?.addEventListener('click', () => { pendingPrompt = 'ask'; }, true);
    const insert = $('#known-copy');
    if (insert) {
      insert.onclick = () => { const text = $('#known-text').value; if (text.trim()) act('known-insert', text); };
      insert.firstChild.textContent = 'Wstaw do czatu ';
    }
  }
  function compose(kind, ctx) {
    const [, instruction] = PROMPTS[kind] || PROMPTS.ask;
    return `${t(instruction)} ${t('Odpowiadaj po polsku.')}\n\n${t('Tytuł')}: ${ctx.title || ''}\n${t('Adres')}: ${ctx.url || ''}\n\n---\n${ctx.text}\n---`;
  }
  function usePrompt(kind) {
    pendingPrompt = kind;
    const ctx = current?.known?.context;
    if (ctx) deliver(ctx); else act('known-attach');
  }
  function deliver(ctx) {
    const kind = pendingPrompt; pendingPrompt = null;
    const text = compose(kind, ctx);
    const area = $('#known-text'); if (area) area.value = text;
    promptSignature = JSON.stringify(ctx);
    act('known-insert', text);
  }

  /* ---------- inspector header ---------- */
  const rail = $('#devtools-rail');
  if (rail) {
    const header = rail.querySelector('header');
    const target = rail.querySelector('#devtools-target');
    const close = rail.querySelector('#devtools-close');
    const title = document.createElement('div'); title.className = 'dt19-title';
    const mark = document.createElement('span'); mark.className = 'dt19-mark'; mark.append(svg('code'));
    const name = document.createElement('strong'); name.textContent = 'Narzędzia deweloperskie';
    title.append(mark, name);
    const pick = button('devtools-pick', 'cursor', 'Wybierz element na stronie (Ctrl+Shift+C)', () => act('inspect-element'), 'dt19-btn');
    const reload = button('devtools-reload', 'reload', 'Odśwież stronę', () => act('reload'), 'dt19-btn');
    close.className = 'dt19-btn';
    header.replaceChildren(title, target, pick, reload, close);
    header.classList.add('dt19-header');
  }

  api.onState(s => {
    current = s;
    const x = s.x19 || {}, media = x.media;
    const has = Boolean(s.x18?.media);
    prev.hidden = !has || !media?.prev; next.hidden = !has || !media?.next;
    if (has && media && (media.title || media.artist)) $('#rail-media-open').title = [media.artist, media.title].filter(Boolean).join(' – ');
    search.hidden = s.preferences.tabsLayout === 'vertical';
    // Known footer
    const known = document.querySelector('#known-drawer');
    if (known && !known.hidden) {
      const ctx = s.known?.context;
      known.style.setProperty('--known-footer', ctx ? '318px' : '150px');
      const disabled = !s.preferences.aiPageContext || s.known?.pending;
      known.querySelectorAll('.known-chip').forEach(c => { c.disabled = disabled; });
      const sig = ctx ? JSON.stringify(ctx) : '';
      if (ctx && sig !== promptSignature) {
        if (pendingPrompt) deliver(ctx);
        else { promptSignature = sig; const area = $('#known-text'); if (area) area.value = compose('ask', ctx); }
      }
      if (!ctx) promptSignature = '';
      if (ctx && !s.known.feedback) $('#known-context-note').textContent = t('Tekst trafia do pola czatu. Wyślesz go sam.');
    }
  });
})();
