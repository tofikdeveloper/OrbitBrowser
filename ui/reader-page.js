(() => {
  'use strict';
  if (window.top !== window) return;
  if (window.__orbitReader) { window.__orbitReader.toggle(); return; }
  const WORDS = {
    en: ['Reader mode', 'Close', 'Smaller text', 'Larger text', 'Theme', 'No article content found on this page.', 'min read'],
    pl: ['Tryb czytania', 'Zamknij', 'Mniejszy tekst', 'Większy tekst', 'Motyw', 'Nie znaleziono głównej treści artykułu.', 'min czytania'],
    de: ['Lesemodus', 'Schließen', 'Kleinere Schrift', 'Größere Schrift', 'Design', 'Kein Artikelinhalt gefunden.', 'Min. Lesezeit'],
    es: ['Modo lectura', 'Cerrar', 'Texto más pequeño', 'Texto más grande', 'Tema', 'No se encontró el contenido principal del artículo.', 'min de lectura'],
    ru: ['Режим чтения', 'Закрыть', 'Меньше текст', 'Больше текст', 'Тема', 'Основной текст статьи не найден.', 'мин чтения']
  };
  const [tTitle, tClose, tSmaller, tLarger, tTheme, tEmpty, tMin] = WORDS[window.__orbitReaderLang] || WORDS.en;
  const THEMES = ['light', 'sepia', 'dark'];
  const store = { get(k, d) { try { return localStorage.getItem('orbit-reader-' + k) ?? d; } catch { return d; } }, set(k, v) { try { localStorage.setItem('orbit-reader-' + k, v); } catch {} } };
  let host = null, overflow = '';

  const DROP = 'script,style,noscript,iframe,form,button,input,select,textarea,nav,aside,footer,header:not(article header),svg,canvas,object,embed,dialog,[role=navigation],[role=complementary],[role=banner],[aria-hidden=true],[hidden]';
  const NOISE = /comment|share|social|related|promo|advert|sponsor|newsletter|subscribe|cookie|banner|sidebar|popup|modal|breadcrumb|footer|menu|outbrain|taboola/i;
  const KEEP_ATTR = { A: ['href'], IMG: ['src', 'alt', 'srcset', 'width', 'height'], SOURCE: ['srcset', 'type', 'media'], TD: ['colspan', 'rowspan'], TH: ['colspan', 'rowspan'], OL: ['start'] };

  function textLength(el) { return (el.innerText || el.textContent || '').trim().length; }
  function candidate() {
    const articles = [...document.querySelectorAll('article')].filter(a => textLength(a) > 400);
    if (articles.length) return articles.sort((a, b) => textLength(b) - textLength(a))[0];
    const scores = new Map();
    for (const p of document.querySelectorAll('p')) {
      const len = (p.textContent || '').trim().length;
      if (len < 60) continue;
      let parent = p.parentElement, weight = 1;
      for (let depth = 0; parent && depth < 3; depth++, parent = parent.parentElement, weight /= 2) {
        const hint = (parent.className || '') + ' ' + (parent.id || '');
        if (typeof hint === 'string' && NOISE.test(hint)) continue;
        scores.set(parent, (scores.get(parent) || 0) + len * weight);
      }
    }
    let best = null, top = 0;
    for (const [el, score] of scores) if (score > top) { best = el; top = score; }
    return top > 500 ? best : document.querySelector('main') || null;
  }
  function clean(source) {
    const copy = source.cloneNode(true);
    copy.querySelectorAll(DROP).forEach(n => n.remove());
    for (const el of [...copy.querySelectorAll('*')]) {
      const hint = (typeof el.className === 'string' ? el.className : '') + ' ' + (el.id || '');
      if (NOISE.test(hint) && textLength(el) < 600 && !el.querySelector('p p')) { el.remove(); continue; }
      const real = el.tagName === 'IMG' ? (el.dataset.orbitReaderSrc || el.getAttribute('src') || '') : '';
      const keep = KEEP_ATTR[el.tagName] || [];
      for (const attr of [...el.attributes]) if (!keep.includes(attr.name)) el.removeAttribute(attr.name);
      if (el.tagName === 'IMG') {
        if (!real || real.startsWith('data:')) { el.remove(); continue; }
        el.setAttribute('src', real);
      }
      if (el.tagName === 'A') {
        const href = el.getAttribute('href') || '';
        if (/^\s*javascript:/i.test(href)) el.removeAttribute('href');
        else if (href) { el.setAttribute('href', new URL(href, location.href).href); el.setAttribute('target', '_top'); }
      }
    }
    for (const img of copy.querySelectorAll('img')) { try { img.src = new URL(img.getAttribute('src'), location.href).href; } catch { img.remove(); } }
    for (const el of [...copy.querySelectorAll('div,span,section')].reverse()) if (!el.textContent.trim() && !el.querySelector('img,picture,video')) el.remove();
    return copy;
  }
  function lazySources(source) {
    // Many sites keep the real image URL in data-src until it scrolls into view.
    for (const img of source.querySelectorAll('img')) {
      const real = img.dataset?.src || img.dataset?.lazySrc || img.dataset?.original;
      if (real && (!img.getAttribute('src') || img.getAttribute('src').startsWith('data:'))) img.dataset.orbitReaderSrc = real;
    }
  }
  const css = `
    :host{all:initial;position:fixed;inset:0;z-index:2147483646;display:block}
    .wrap{position:absolute;inset:0;overflow:auto;background:var(--bg);color:var(--fg);transition:background .2s,color .2s;
      font:var(--size)/1.7 Georgia,"Iowan Old Style","Times New Roman",serif;-webkit-font-smoothing:antialiased}
    .wrap[data-theme=light]{--bg:#fbfbfa;--fg:#1f2023;--muted:#6b6e75;--line:#e4e4e0;--link:#2f56d6;--bar:rgba(251,251,250,.92)}
    .wrap[data-theme=sepia]{--bg:#f6efe2;--fg:#3b3127;--muted:#7c6d5c;--line:#e5d9c4;--link:#9a4b12;--bar:rgba(246,239,226,.92)}
    .wrap[data-theme=dark]{--bg:#18191c;--fg:#dcdde0;--muted:#8d9098;--line:#2c2e33;--link:#8fb0ff;--bar:rgba(24,25,28,.92)}
    .bar{position:sticky;top:0;display:flex;align-items:center;gap:4px;padding:10px 18px;background:var(--bar);backdrop-filter:blur(10px);
      border-bottom:1px solid var(--line);font:13px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;color:var(--muted)}
    .bar .label{margin-right:auto;font-weight:600;letter-spacing:.2px}
    button{all:unset;cursor:pointer;min-width:32px;height:32px;padding:0 8px;box-sizing:border-box;border-radius:8px;display:grid;place-items:center;color:var(--fg);font:600 13px "Segoe UI",system-ui,sans-serif}
    button:hover{background:var(--line)}button:focus-visible{outline:2px solid var(--link)}
    .dot{width:14px;height:14px;border-radius:50%;border:1px solid var(--muted)}
    article{max-width:680px;margin:0 auto;padding:44px 24px 120px}
    article .body{max-width:none;margin:0;padding:0}
    .site{font:600 12px "Segoe UI",system-ui,sans-serif;letter-spacing:.4px;text-transform:uppercase;color:var(--muted)}
    h1.title{font:700 calc(var(--size) * 1.9)/1.2 "Segoe UI Variable Display","Segoe UI",system-ui,sans-serif;margin:10px 0 8px;letter-spacing:-.4px}
    .meta{font:13px "Segoe UI",system-ui,sans-serif;color:var(--muted);padding-bottom:26px;margin-bottom:30px;border-bottom:1px solid var(--line)}
    .body h1,.body h2,.body h3,.body h4{font-family:"Segoe UI Variable Display","Segoe UI",system-ui,sans-serif;line-height:1.3;margin:1.6em 0 .5em}
    .body p,.body ul,.body ol,.body blockquote,.body pre,.body figure,.body table{margin:0 0 1.1em}
    .body img,.body video,.body picture{max-width:100%;height:auto;border-radius:6px;display:block;margin:1.2em auto}
    .body figcaption{font:13px "Segoe UI",system-ui,sans-serif;color:var(--muted);text-align:center}
    .body a{color:var(--link);text-underline-offset:2px}
    .body blockquote{border-left:3px solid var(--line);padding-left:1em;color:var(--muted);font-style:italic}
    .body pre,.body code{font-family:"Cascadia Code",Consolas,monospace;font-size:.85em}
    .body pre{background:var(--line);padding:12px 14px;border-radius:8px;overflow:auto}
    .body table{border-collapse:collapse;font-size:.9em;display:block;overflow:auto}.body td,.body th{border:1px solid var(--line);padding:6px 8px}
    .empty{font:15px "Segoe UI",system-ui,sans-serif;color:var(--muted);text-align:center;padding-top:80px}
    @media (prefers-reduced-motion:reduce){.wrap{transition:none}}`;

  function make(tag, cls, text) { const el = document.createElement(tag); if (cls) el.className = cls; if (text) el.textContent = text; return el; }
  function open() {
    const source = candidate();
    lazySources(document);
    host = document.createElement('orbit-reader');
    const root = host.attachShadow({ mode: 'closed' });
    const sheet = new CSSStyleSheet(); sheet.replaceSync(css); root.adoptedStyleSheets = [sheet];
    const wrap = make('div', 'wrap'); wrap.dataset.theme = store.get('theme', matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
    let size = Math.min(26, Math.max(14, Number(store.get('size', 19)) || 19));
    wrap.style.setProperty('--size', size + 'px');
    const bar = make('div', 'bar'); bar.append(make('span', 'label', tTitle));
    const btn = (label, text, fn) => { const b = make('button', '', text); b.title = label; b.setAttribute('aria-label', label); b.onclick = fn; return b; };
    bar.append(
      btn(tSmaller, 'A−', () => { size = Math.max(14, size - 1); wrap.style.setProperty('--size', size + 'px'); store.set('size', size); }),
      btn(tLarger, 'A+', () => { size = Math.min(26, size + 1); wrap.style.setProperty('--size', size + 'px'); store.set('size', size); }),
      (() => { const b = btn(tTheme, '', () => { const next = THEMES[(THEMES.indexOf(wrap.dataset.theme) + 1) % THEMES.length]; wrap.dataset.theme = next; store.set('theme', next); }); b.append(make('span', 'dot')); return b; })(),
      btn(tClose + ' (Esc)', '✕', close));
    const article = make('article');
    if (source) {
      const body = clean(source); body.className = 'body';
      const heading = (document.querySelector('meta[property="og:title"]')?.content || document.querySelector('h1')?.textContent || document.title || '').trim();
      const firstH1 = body.querySelector('h1'); if (firstH1 && firstH1.textContent.trim() === heading) firstH1.remove();
      const words = (body.textContent || '').trim().split(/\s+/).length;
      article.append(make('div', 'site', location.hostname.replace(/^www\./, '')), make('h1', 'title', heading), make('div', 'meta', `${Math.max(1, Math.round(words / 220))} ${tMin}`), body);
    } else article.append(make('p', 'empty', tEmpty));
    wrap.append(bar, article); root.append(wrap);
    overflow = document.documentElement.style.overflow;
    document.documentElement.style.overflow = 'hidden';
    document.documentElement.append(host);
    wrap.tabIndex = -1; wrap.focus();
    wrap.addEventListener('keydown', e => { if (e.key === 'Escape') { e.stopPropagation(); close(); } });
  }
  function close() { host?.remove(); host = null; document.documentElement.style.overflow = overflow; }
  function toggle() { host ? close() : open(); }
  Object.defineProperty(window, '__orbitReader', { value: Object.freeze({ toggle, close }) });
  open();
})();
