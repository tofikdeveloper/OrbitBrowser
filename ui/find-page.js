(() => {
  'use strict';
  if (window.top !== window) return;
  if (window.__orbitFind) { window.__orbitFind.open(); return; }
  const LIMIT = 2000;
  const WORDS = {
    en: ['Find on page', 'No results', 'of', 'Previous', 'Next', 'Close'],
    pl: ['Znajdź na stronie', 'Brak wyników', 'z', 'Poprzedni', 'Następny', 'Zamknij'],
    de: ['Auf Seite suchen', 'Keine Treffer', 'von', 'Zurück', 'Weiter', 'Schließen'],
    es: ['Buscar en la página', 'Sin resultados', 'de', 'Anterior', 'Siguiente', 'Cerrar'],
    ru: ['Найти на странице', 'Нет совпадений', 'из', 'Назад', 'Далее', 'Закрыть']
  };
  const [tFind, tNone, tOf, tPrev, tNext, tClose] = WORDS[window.__orbitFindLang] || WORDS.en;
  const SKIP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'TEXTAREA', 'INPUT', 'SELECT', 'OPTION', 'SVG']);
  const dark = matchMedia('(prefers-color-scheme: dark)').matches;
  let host, root, input, count, ranges = [], index = -1, timer = 0, lastQuery = '';

  const pageSheet = new CSSStyleSheet();
  pageSheet.replaceSync('::highlight(orbit-find){background-color:#ffe169;color:#111}::highlight(orbit-find-current){background-color:#ff9a3c;color:#111}');

  const css = `
    :host{all:initial;position:fixed;top:10px;right:18px;z-index:2147483647;font:13px/1.2 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}
    .bar{display:flex;align-items:center;gap:2px;padding:5px 5px 5px 12px;border-radius:10px;
      background:${dark ? '#26282d' : '#ffffff'};color:${dark ? '#e8e9ec' : '#1c1d21'};
      border:1px solid ${dark ? '#3a3d44' : '#d9dce2'};box-shadow:0 8px 28px rgba(0,0,0,${dark ? '.45' : '.14'});
      animation:in .14s ease-out}
    @keyframes in{from{opacity:0;transform:translateY(-6px)}}
    @media (prefers-reduced-motion:reduce){.bar{animation:none}}
    input{all:unset;width:210px;padding:5px 0;color:inherit;caret-color:#496aee}
    input::placeholder{color:${dark ? '#8b8f98' : '#8a8f99'}}
    .count{min-width:58px;padding:0 8px;text-align:right;font-size:12px;color:${dark ? '#9ea2ab' : '#6f747e'};font-variant-numeric:tabular-nums;white-space:nowrap}
    .miss .count{color:#e5484d}
    .sep{width:1px;height:18px;margin:0 4px;background:${dark ? '#3a3d44' : '#e3e5ea'}}
    button{all:unset;display:grid;place-items:center;width:28px;height:28px;border-radius:7px;cursor:pointer;color:inherit}
    button:hover{background:${dark ? '#34373e' : '#eef0f3'}}
    button:focus-visible{outline:2px solid #496aee}
    svg{width:16px;height:16px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}`;

  function svg(d) {
    const ns = 'http://www.w3.org/2000/svg', s = document.createElementNS(ns, 'svg'), p = document.createElementNS(ns, 'path');
    s.setAttribute('viewBox', '0 0 24 24'); p.setAttribute('d', d); s.append(p); return s;
  }
  function button(label, d, fn) {
    const b = document.createElement('button');
    b.type = 'button'; b.title = label; b.setAttribute('aria-label', label); b.append(svg(d));
    b.addEventListener('click', fn); return b;
  }
  function build() {
    host = document.createElement('orbit-find');
    root = host.attachShadow({ mode: 'closed' });
    const sheet = new CSSStyleSheet(); sheet.replaceSync(css); root.adoptedStyleSheets = [sheet];
    const bar = document.createElement('div'); bar.className = 'bar'; bar.setAttribute('role', 'search');
    input = document.createElement('input'); input.placeholder = tFind; input.spellcheck = false; input.setAttribute('aria-label', tFind);
    count = document.createElement('span'); count.className = 'count'; count.setAttribute('aria-live', 'polite');
    const sep = document.createElement('span'); sep.className = 'sep';
    bar.append(input, count, sep,
      button(tPrev + ' (Shift+Enter)', 'm6 15 6-6 6 6', () => step(-1)),
      button(tNext + ' (Enter)', 'm6 9 6 6 6-6', () => step(1)),
      button(tClose + ' (Esc)', 'm6 6 12 12M18 6 6 18', close));
    root.append(bar);
    input.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(search, ranges.length > 400 ? 160 : 70); });
    input.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter') { e.preventDefault(); if (input.value !== lastQuery) search(); step(e.shiftKey ? -1 : 1); }
      else if (e.key === 'Escape') { e.preventDefault(); close(); }
    });
    for (const type of ['keyup', 'keypress']) input.addEventListener(type, e => e.stopPropagation());
  }
  function visible(el, cache) {
    let v = cache.get(el);
    if (v === undefined) {
      v = !SKIP.has(el.tagName.toUpperCase()) && (el.checkVisibility ? el.checkVisibility({ visibilityProperty: true }) : el.offsetParent !== null || el === document.body);
      cache.set(el, v);
    }
    return v;
  }
  function search() {
    const query = input.value;
    lastQuery = query; ranges = []; index = -1;
    if (query) {
      const needle = query.toLocaleLowerCase(), cache = new Map();
      const walk = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {
        acceptNode: n => n.nodeValue.length >= needle.length && n.parentElement && !n.parentElement.closest('orbit-find') && visible(n.parentElement, cache) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT
      });
      let node;
      outer: while ((node = walk.nextNode())) {
        const text = node.nodeValue.toLocaleLowerCase();
        let at = text.indexOf(needle);
        while (at !== -1) {
          const r = new Range(); r.setStart(node, at); r.setEnd(node, at + query.length); ranges.push(r);
          if (ranges.length >= LIMIT) break outer;
          at = text.indexOf(needle, at + needle.length);
        }
      }
      const top = window.scrollY + 1;
      index = ranges.findIndex(r => r.getBoundingClientRect().top + window.scrollY >= top);
      if (index < 0 && ranges.length) index = 0;
    }
    paint(true);
  }
  function paint(scroll) {
    if (!window.CSS?.highlights) return;
    CSS.highlights.set('orbit-find', new Highlight(...ranges));
    if (index >= 0 && ranges[index]) CSS.highlights.set('orbit-find-current', new Highlight(ranges[index]));
    else CSS.highlights.delete('orbit-find-current');
    const bar = root.querySelector('.bar');
    bar.classList.toggle('miss', Boolean(input.value) && !ranges.length);
    count.textContent = !input.value ? '' : !ranges.length ? tNone : `${index + 1} ${tOf} ${ranges.length}${ranges.length >= LIMIT ? '+' : ''}`;
    if (scroll && index >= 0) {
      const rect = ranges[index].getBoundingClientRect();
      if (rect.top < 70 || rect.bottom > innerHeight - 30 || rect.left < 0 || rect.right > innerWidth) {
        ranges[index].startContainer.parentElement?.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
      }
    }
  }
  function step(direction) {
    if (!host?.isConnected) { open(); return; }
    if (!ranges.length) return;
    index = (index + direction + ranges.length) % ranges.length;
    paint(true);
  }
  function open() {
    if (!host) build();
    if (!document.adoptedStyleSheets.includes(pageSheet)) document.adoptedStyleSheets = [...document.adoptedStyleSheets, pageSheet];
    if (!host.isConnected) {
      document.documentElement.append(host);
      const selection = String(getSelection() || '').trim();
      if (selection && selection.length < 120 && !selection.includes('\n')) input.value = selection;
      if (input.value) search();
    }
    input.focus(); input.select();
  }
  function close() {
    clearTimeout(timer);
    CSS.highlights?.delete('orbit-find'); CSS.highlights?.delete('orbit-find-current');
    const current = ranges[index];
    host?.remove(); ranges = []; index = -1; lastQuery = '';
    if (current) { const s = getSelection(); s.removeAllRanges(); s.addRange(current); }
  }
  Object.defineProperty(window, '__orbitFind', { value: Object.freeze({ open, close, step }) });
  open();
})();
