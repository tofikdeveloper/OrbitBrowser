cfg => {
  'use strict';
  // Orbit 0.28 page script: link previews on hover, reading time with a
  // progress bar and masked e-mail addresses on sign-up forms.
  if (window.__orbitPage29 || window.top !== window) return;
  window.__orbitPage29 = true;
  const ipc = window.ipc;
  const post = (type, value) => { try { ipc?.postMessage(JSON.stringify({ type, value })); } catch {} };
  const WORDS = {
    'Ukryj adres e-mail': ['Hide your email', 'Ocultar tu correo', 'Скрыть адрес почты', 'E-Mail-Adresse verbergen'],
    'Alias Twojego adresu': ['Alias of your address', 'Alias de tu dirección', 'Псевдоним вашего адреса', 'Alias deiner Adresse'],
    'Trafia do Twojej skrzynki. Zobaczysz, kto przekazał adres dalej.': ['Arrives in your inbox. You will see who passed it on.', 'Llega a tu bandeja. Verás quién lo compartió.', 'Письма приходят к вам. Видно, кто передал адрес.', 'Landet in deinem Postfach. Du siehst, wer sie weitergibt.'],
    'Adres jednorazowy': ['Disposable address', 'Dirección desechable', 'Одноразовый адрес', 'Wegwerfadresse'],
    'Nowa skrzynka bez Twoich danych. Wiadomości przeczytasz w Orbit.': ['A new inbox without your details. Read the mail in Orbit.', 'Un buzón nuevo sin tus datos. Lee el correo en Orbit.', 'Новый ящик без ваших данных. Письма — в Orbit.', 'Ein neues Postfach ohne deine Daten. Lies die Mails in Orbit.'],
    'Tworzenie adresu…': ['Creating address…', 'Creando dirección…', 'Создание адреса…', 'Adresse wird erstellt…'],
    'Nie udało się utworzyć adresu.': ['Could not create the address.', 'No se pudo crear la dirección.', 'Не удалось создать адрес.', 'Adresse konnte nicht erstellt werden.'],
    'Ustaw adres do aliasów': ['Set up your alias address', 'Configura tu dirección para alias', 'Укажите адрес для псевдонимов', 'Adresse für Aliasse festlegen'],
    'Gmail, Outlook, iCloud lub Proton.': ['Gmail, Outlook, iCloud or Proton.', 'Gmail, Outlook, iCloud o Proton.', 'Gmail, Outlook, iCloud или Proton.', 'Gmail, Outlook, iCloud oder Proton.'],
    'Twoja poczta nie obsługuje aliasów z „+”.': ['Your mail provider does not support “+” aliases.', 'Tu correo no admite alias con “+”.', 'Ваша почта не поддерживает псевдонимы с «+».', 'Dein Anbieter unterstützt keine „+“-Aliasse.'],
    'Użyty wcześniej na tej stronie': ['Used before on this site', 'Usado antes en este sitio', 'Уже использовался на этом сайте', 'Schon auf dieser Seite verwendet'],
    'min czytania': ['min read', 'min de lectura', 'мин чтения', 'Min. Lesezeit'],
    'Plik': ['File', 'Archivo', 'Файл', 'Datei'],
  };
  const LANGS = ['en', 'es', 'ru', 'de'];
  const t = s => { const i = LANGS.indexOf(cfg.lang); return i >= 0 && WORDS[s] ? WORDS[s][i] : s; };
  const ACCENT = { blue: '#4f7cff', violet: '#8b5cf6', teal: '#14b8a6', rose: '#f43f5e', amber: '#f59e0b' }[cfg.accent] || '#4f7cff';

  /* ---------------- Orbit's layer on the page ---------------- */
  let host = null, root = null;
  const CSS = `
:host{all:initial}
*{box-sizing:border-box;font-family:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}
.bar{position:fixed;left:0;top:0;height:3px;width:0;background:${ACCENT};border-radius:0 3px 3px 0;transition:width .12s linear,opacity .3s;pointer-events:none;opacity:.95}
.card{position:fixed;width:330px;border-radius:14px;overflow:hidden;background:#fff;color:#1d2230;border:1px solid rgba(20,30,60,.12);box-shadow:0 16px 40px rgba(20,30,60,.18),0 2px 6px rgba(20,30,60,.08);pointer-events:none;opacity:0;transform:translateY(4px) scale(.985);transition:opacity .14s ease,transform .14s ease}
.card.on{opacity:1;transform:none}
.card img{display:block;width:100%;height:150px;object-fit:cover;background:#eef1f6}
.body{padding:11px 14px 13px}
.site{display:flex;gap:6px;align-items:center;font-size:11.5px;color:#6b7385;margin-bottom:4px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.site b{font-weight:600;color:${ACCENT}}
.title{font-size:14px;font-weight:600;line-height:1.3;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
.desc{font-size:12.5px;line-height:1.4;color:#545c6e;margin-top:4px;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
.chip{position:fixed;width:26px;height:26px;border-radius:8px;border:1px solid rgba(20,30,60,.14);background:#fff;color:${ACCENT};display:grid;place-items:center;cursor:pointer;pointer-events:auto;box-shadow:0 2px 6px rgba(20,30,60,.12);padding:0}
.chip:hover{background:#f3f6ff}
.chip svg{width:15px;height:15px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.menu{position:fixed;width:330px;border-radius:14px;background:#fff;color:#1d2230;border:1px solid rgba(20,30,60,.12);box-shadow:0 16px 40px rgba(20,30,60,.18);padding:6px;pointer-events:auto}
.menu h4{margin:6px 10px 6px;font-size:11px;font-weight:600;letter-spacing:.04em;text-transform:uppercase;color:#7a8296}
.opt{display:flex;gap:10px;width:100%;text-align:left;border:0;background:transparent;border-radius:10px;padding:9px 10px;cursor:pointer;color:inherit;font-size:13px}
.opt:hover,.opt:focus-visible{background:#f1f4fb;outline:none}
.opt[disabled]{cursor:default;opacity:.65}
.opt[disabled]:hover{background:transparent}
.opt i{flex:none;width:30px;height:30px;border-radius:9px;display:grid;place-items:center;background:color-mix(in srgb,${ACCENT} 13%,transparent);color:${ACCENT};font-style:normal;font-size:15px}
.opt span{display:flex;flex-direction:column;gap:2px;min-width:0}
.opt b{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.opt small{font-size:11.5px;color:#6b7385;line-height:1.35}
@media (prefers-color-scheme:dark){
.card,.menu{background:#20242d;color:#e8ebf2;border-color:rgba(255,255,255,.1);box-shadow:0 16px 40px rgba(0,0,0,.45)}
.card img{background:#2a2f3a}.site,.opt small,.menu h4{color:#9aa2b4}.desc{color:#b8bfcc}
.chip{background:#20242d;border-color:rgba(255,255,255,.14)}.chip:hover{background:#2a2f3a}
.opt:hover,.opt:focus-visible{background:#2a2f3a}}`;
  function layer() {
    if (!root) {
      host = document.createElement('orbit-ui29');
      host.style.cssText = 'all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none';
      root = host.attachShadow({ mode: 'closed' });
      const style = document.createElement('style'); style.textContent = CSS; root.append(style);
    }
    if (!host.isConnected) (document.body || document.documentElement).append(host);
    return root;
  }
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };

  /* ---------------- reading time ---------------- */
  let article = null, words = 0, bar = null, sent = -1, sentAt = 0, later = 0;
  function measure() {
    if (!cfg.reading || !document.body) return;
    const picks = [...document.querySelectorAll('article,[role="main"],main,[itemprop="articleBody"],.post-content,.entry-content,.article-body,.article-content')];
    picks.push(document.body);
    let best = null, bestN = 0, bestP = 0;
    for (const c of picks) {
      let n = 0, paras = 0;
      for (const p of c.querySelectorAll('p')) {
        if (p.closest('nav,aside,footer,header,form,[role="navigation"],[aria-hidden="true"]')) continue;
        const text = p.textContent || '';
        if (text.length < 60) continue;
        paras++;
        n += text.trim().split(/\s+/).length;
      }
      // prefer the smallest element that still holds most of the text
      if (n > bestN * 1.15 || (best === document.body && n >= bestN * 0.85 && c !== document.body)) { best = c; bestN = Math.max(n, bestN); bestP = paras; }
    }
    const ok = bestN >= 300 && bestP >= 4;
    article = ok ? best : null; words = ok ? bestN : 0;
    progress(true);
  }
  function progress(force) {
    let p = 0;
    if (article) {
      const r = article.getBoundingClientRect(), h = Math.max(1, r.height - innerHeight * 0.6);
      p = Math.min(1, Math.max(0, -r.top / h));
      if (document.scrollingElement && document.scrollingElement.scrollHeight - innerHeight < 50) p = 1;
    }
    const scrollable = article && document.documentElement.scrollHeight > innerHeight * 1.3;
    if (scrollable) {
      const layerRoot = layer();
      if (!bar) { bar = el('div', 'bar'); layerRoot.append(bar); }
      bar.style.width = (p * 100).toFixed(2) + '%';
      bar.style.opacity = p > 0.003 ? '.95' : '0';
    } else if (bar) bar.style.width = '0';
    const now = Date.now();
    if (!force && Math.abs(p - sent) > 0.05 && now - sentAt <= 1200) {
      // Too soon after the last report: send it once the pause is over.
      if (!later) later = setTimeout(() => { later = 0; progress(false); }, 1250 - (now - sentAt));
      return;
    }
    if (force || Math.abs(p - sent) > 0.05) {
      clearTimeout(later); later = 0;
      sent = p; sentAt = now;
      post('page29-read', { words, progress: Math.round(p * 100) / 100 });
    }
  }
  if (cfg.reading) {
    let queued = false;
    addEventListener('scroll', () => { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; progress(false); }); }, { passive: true, capture: true });
    addEventListener('load', () => setTimeout(measure, 400));
    if (document.readyState !== 'loading') setTimeout(measure, 600); else document.addEventListener('DOMContentLoaded', () => setTimeout(measure, 600));
    // pages that load articles later (single-page apps)
    let last = location.href;
    setInterval(() => { if (location.href !== last) { last = location.href; setTimeout(measure, 900); } else if (!article && document.visibilityState === 'visible') measure(); }, 4000);
  }

  /* ---------------- link previews ---------------- */
  let over = null, timer = 0, pending = null, card = null, ask = 0;
  const page = () => location.href.split('#')[0];
  function eligible(a) {
    let u; try { u = new URL(a.href, location.href); } catch { return false; }
    if (!/^https?:$/.test(u.protocol) || u.username || u.password) return false;
    if (u.href.split('#')[0] === page()) return false;
    if (a.closest('nav,[role="navigation"],[role="menu"],[role="menubar"],[role="tab"],[role="tablist"],[contenteditable=""],[contenteditable="true"],header')) return false;
    const r = a.getBoundingClientRect();
    return r.width > 0 && r.height > 0;
  }
  function hide() {
    if (card) { const c = card; card = null; c.classList.remove('on'); setTimeout(() => c.remove(), 160); }
  }
  function place(node, rect, w, h) {
    const below = rect.bottom + 8 + h < innerHeight || rect.top < h + 16;
    node.style.left = Math.max(8, Math.min(innerWidth - w - 8, rect.left)) + 'px';
    node.style.top = (below ? rect.bottom + 8 : rect.top - h - 8) + 'px';
  }
  function show(data, a) {
    hide();
    if (!data || data.failed || (!data.title && !data.description)) return;
    const box = el('div', 'card');
    if (data.image && /^data:image\//.test(data.image)) { const img = el('img'); img.alt = ''; img.src = data.image; box.append(img); }
    const body = el('div', 'body');
    let hostName = ''; try { hostName = new URL(data.url || a.href).hostname.replace(/^www\./, ''); } catch {}
    const site = el('div', 'site');
    if (data.site && data.site.toLowerCase() !== hostName) { site.append(el('b', '', data.site), document.createTextNode(' · ' + hostName)); } else site.append(el('b', '', hostName));
    body.append(site, el('div', 'title', data.title || (data.file ? t('Plik') : hostName)));
    if (data.description) body.append(el('div', 'desc', data.description));
    box.append(body);
    layer().append(box);
    const h = box.getBoundingClientRect().height || 220;
    place(box, a.getBoundingClientRect(), 330, h);
    card = box;
    requestAnimationFrame(() => box.classList.add('on'));
  }
  if (cfg.preview) {
    document.addEventListener('mouseover', e => {
      const a = e.target?.closest?.('a[href]');
      if (!a || a === over) return;
      over = a; clearTimeout(timer); hide(); pending = null;
      if (!eligible(a)) return;
      timer = setTimeout(() => {
        if (over !== a) return;
        pending = { id: 'p' + (++ask), a };
        post('page29-peek', { url: new URL(a.href, location.href).href, ask: pending.id });
      }, 650);
    }, true);
    document.addEventListener('mouseout', e => {
      const a = e.target?.closest?.('a[href]');
      if (a && a === over && !a.contains(e.relatedTarget)) { over = null; pending = null; clearTimeout(timer); hide(); }
    }, true);
    for (const ev of ['scroll', 'mousedown', 'keydown', 'blur', 'wheel']) addEventListener(ev, () => { clearTimeout(timer); pending = null; hide(); }, { capture: true, passive: true });
  }

  /* ---------------- masked e-mail addresses ---------------- */
  const SIGNUP = /(sign[\s-]?up|register|registration|create (an |your )?account|join (now|free)|newsletter|subscribe|zarejestruj|rejestracj|za[łl][oó][żz] konto|utw[oó]rz konto|stw[oó]rz konto|nowe konto|zapisz si[ęe]|crear (una )?cuenta|reg[ií]strate|suscr[ií]bete|konto erstellen|registrieren|anmelden.*newsletter|созда(ть|йте) (аккаунт|учетн)|зарегистр|регистрац|подписаться)/i;
  let chip = null, menu = null, field = null, maskAsk = null;
  const MAIL_ICON = '<svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="3"/><path d="m4 7 8 6 8-6"/><path d="M15 17h6"/></svg>';
  function emailField(n) {
    if (!(n instanceof HTMLInputElement) || n.readOnly || n.disabled) return false;
    const type = (n.type || 'text').toLowerCase();
    if (type === 'email') return true;
    if (!['text', ''].includes(type)) return false;
    return /e-?mail/i.test([n.name, n.id, n.autocomplete, n.placeholder, n.getAttribute('aria-label')].join(' '));
  }
  function signup(n) {
    const scope = n.form || n.closest('form,[role="form"],dialog,[role="dialog"],section,main') || document.body;
    const pw = [...scope.querySelectorAll('input[type="password"]')];
    if (pw.some(p => /new-password/i.test(p.autocomplete)) || pw.length >= 2) return true;
    const text = ((scope.innerText || '').slice(0, 5000) + ' ' + document.title + ' ' + location.pathname.replace(/[-_/]/g, ' '));
    return SIGNUP.test(text);
  }
  function closeMask() { menu?.remove(); menu = null; chip?.remove(); chip = null; maskAsk = null; }
  function fill(value) {
    if (!field) return;
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
    field.focus();
    if (set) set.call(field, value); else field.value = value;
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  function option(icon, title, sub, onPick, disabled) {
    const b = el('button', 'opt'); b.type = 'button';
    const i = el('i', '', icon); const s = el('span'); s.append(el('b', '', title)); if (sub) s.append(el('small', '', sub));
    b.append(i, s);
    if (disabled) b.disabled = true; else b.addEventListener('mousedown', e => { e.preventDefault(); e.stopPropagation(); onPick(b); });
    return b;
  }
  function placeChip() {
    if (!chip || !field) return;
    const r = field.getBoundingClientRect();
    if (!r.width || r.bottom < 0 || r.top > innerHeight) { chip.style.display = 'none'; return; }
    chip.style.display = '';
    chip.style.left = (r.right - 32) + 'px';
    chip.style.top = (r.top + (r.height - 26) / 2) + 'px';
    if (menu) place(menu, r, 330, menu.getBoundingClientRect().height || 200);
  }
  function openMenu(data) {
    menu?.remove();
    menu = el('div', 'menu'); menu.setAttribute('role', 'menu');
    menu.addEventListener('mousedown', e => e.preventDefault());
    menu.append(el('h4', '', t('Ukryj adres e-mail')));
    if (data.alias) {
      menu.append(option('+', data.alias, t('Trafia do Twojej skrzynki. Zobaczysz, kto przekazał adres dalej.'), () => { fill(data.alias); post('page29-mask-used', { address: data.alias }); closeMask(); }));
    } else if (!data.base) {
      menu.append(option('+', t('Ustaw adres do aliasów'), t('Gmail, Outlook, iCloud lub Proton.'), () => { post('page29-mask-setup', {}); closeMask(); }));
    } else if (!data.plus) {
      menu.append(option('+', t('Alias Twojego adresu'), t('Twoja poczta nie obsługuje aliasów z „+”.'), null, true));
    }
    if (data.temp) {
      menu.append(option('⏳', t('Adres jednorazowy'), t('Nowa skrzynka bez Twoich danych. Wiadomości przeczytasz w Orbit.'), b => {
        b.disabled = true; b.querySelector('b').textContent = t('Tworzenie adresu…');
        maskAsk = 'm' + (++ask);
        post('page29-mask-temp', { ask: maskAsk });
      }));
    }
    for (const used of data.used || []) {
      if (typeof used === 'string' && used !== data.alias) menu.append(option('↺', used, t('Użyty wcześniej na tej stronie'), () => { fill(used); closeMask(); }));
    }
    layer().append(menu);
    placeChip();
  }
  if (cfg.mask) {
    document.addEventListener('focusin', e => {
      const n = e.composedPath?.()[0] || e.target;
      if (n === field && chip) return;
      if (!emailField(n) || !signup(n)) { if (!menu) closeMask(); return; }
      closeMask(); field = n;
      chip = document.createElement('button'); chip.className = 'chip'; chip.type = 'button';
      chip.title = t('Ukryj adres e-mail'); chip.setAttribute('aria-label', t('Ukryj adres e-mail'));
      chip.innerHTML = MAIL_ICON;
      chip.addEventListener('mousedown', ev => {
        ev.preventDefault(); ev.stopPropagation();
        if (menu) { menu.remove(); menu = null; return; }
        maskAsk = 'm' + (++ask);
        post('page29-mask-ask', { ask: maskAsk });
      });
      layer().append(chip);
      placeChip();
    }, true);
    document.addEventListener('focusout', e => {
      if (e.target !== field) return;
      setTimeout(() => { if (document.activeElement !== field) closeMask(); }, 180);
    }, true);
    addEventListener('scroll', placeChip, { capture: true, passive: true });
    addEventListener('resize', placeChip, { passive: true });
  }

  if (cfg.test) {
    window.__orbit29test = () => ({
      card: card ? { title: card.querySelector('.title')?.textContent, desc: card.querySelector('.desc')?.textContent, image: !!card.querySelector('img'), site: card.querySelector('.site')?.textContent } : null,
      chip: !!chip?.isConnected, menu: menu ? [...menu.querySelectorAll('.opt b')].map(b => b.textContent) : null,
      bar: bar ? parseFloat(bar.style.width) : null, words,
      press: i => { const o = menu?.querySelectorAll('.opt')[i]; o?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true })); return !!o; },
      chipClick: () => chip?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true })),
    });
  }
  Object.defineProperty(window, '__orbit29', {
    configurable: false, enumerable: false,
    value: Object.freeze({
      peek(id, data) { if (pending && pending.id === id && over === pending.a) { const a = pending.a; pending = null; show(data, a); } },
      mask(id, data) {
        if (id !== maskAsk || !field) return;
        if (data?.fill) { fill(data.fill); closeMask(); return; }
        if (data?.error) { const b = menu?.querySelector('.opt:disabled b'); if (b) b.textContent = t('Nie udało się utworzyć adresu.'); return; }
        openMenu(data || {});
      },
    }),
  });
}
