cfg => {
  'use strict';
  if (window.__orbitPage20) return;
  const isTop = window.top === window;
  const ipc = window.ipc;
  const post = (type, value) => { try { ipc?.postMessage(JSON.stringify({ type, value })); } catch {} };
  const L = {
    pl: { fill: 'Wypełnij', fillTitle: 'Wypełnij formularz danymi z Orbit', limit: 'Limit czasu wykorzystany', spent: 'Dzisiejszy limit dla {host} to {m} min.', more: 'Jeszcze 5 minut', close: 'Zamknij kartę', rest: 'Zrób sobie przerwę.' },
    en: { fill: 'Fill', fillTitle: 'Fill the form with data saved in Orbit', limit: 'Time limit reached', spent: 'Your daily limit for {host} is {m} min.', more: '5 more minutes', close: 'Close tab', rest: 'Time for a break.' },
    es: { fill: 'Rellenar', fillTitle: 'Rellenar el formulario con datos de Orbit', limit: 'Límite de tiempo alcanzado', spent: 'Tu límite diario para {host} es de {m} min.', more: '5 minutos más', close: 'Cerrar pestaña', rest: 'Tómate un descanso.' },
    ru: { fill: 'Заполнить', fillTitle: 'Заполнить форму данными из Orbit', limit: 'Лимит времени исчерпан', spent: 'Дневной лимит для {host} — {m} мин.', more: 'Ещё 5 минут', close: 'Закрыть вкладку', rest: 'Пора сделать перерыв.' },
    de: { fill: 'Ausfüllen', fillTitle: 'Formular mit in Orbit gespeicherten Daten ausfüllen', limit: 'Zeitlimit erreicht', spent: 'Dein Tageslimit für {host} beträgt {m} Min.', more: 'Noch 5 Minuten', close: 'Tab schließen', rest: 'Zeit für eine Pause.' }
  };
  const T = L[cfg.lang] || L.en;

  /* ---------- typed input: only real typing protects a tab from freezing ---------- */
  const markTyped = e => {
    if (!e.isTrusted) return;
    const t = e.target;
    if (!t || !(t.matches?.('input,textarea,select,[contenteditable],[contenteditable] *'))) return;
    if (isTop) window.__orbitTyped20 = { at: Date.now() };
    else { try { window.top.postMessage({ __orbitTyped20: 1 }, '*'); } catch {} }
  };
  addEventListener('input', markTyped, true);
  addEventListener('change', markTyped, true);
  if (isTop) {
    addEventListener('message', e => { if (e.source !== window && e.data && e.data.__orbitTyped20 === 1) window.__orbitTyped20 = { frame: true, at: Date.now() }; });
    addEventListener('submit', () => setTimeout(() => { if (!window.__orbitTyped20?.frame) window.__orbitTyped20 = null; }, 0), true);
  }
  if (!isTop) return;

  /* ---------- closed shadow UI ---------- */
  let host, root;
  function ui() {
    if (root && host.isConnected) return root;
    host = document.createElement('orbit-overlay20');
    host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483646;pointer-events:none;';
    root = host.attachShadow({ mode: 'closed' });
    const style = document.createElement('style');
    style.textContent = `
      :host{all:initial}*{box-sizing:border-box;font-family:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}
      .chip{position:fixed;pointer-events:auto;display:flex;align-items:center;gap:6px;height:28px;padding:0 11px 0 8px;border-radius:14px;border:1px solid #cfd8ea;background:#fff;color:#1c3b74;font-size:12px;font-weight:600;cursor:pointer;box-shadow:0 6px 18px #1a2a4a26;animation:in .14s ease-out}
      .chip:hover{background:#eef3ff}.chip svg{width:15px;height:15px;stroke:currentColor;fill:none;stroke-width:1.8}
      .ring{position:fixed;width:30px;height:30px;margin:-15px 0 0 -15px;pointer-events:none}
      .ring circle{fill:none;stroke-width:3}.ring .bg{stroke:#0002}.ring .fg{stroke:#4f7cff;stroke-dasharray:75.4;stroke-dashoffset:75.4;transition:stroke-dashoffset .35s linear}
      .limit{position:fixed;inset:0;pointer-events:auto;display:grid;place-items:center;background:radial-gradient(circle at 50% 40%,#1d2742f2,#0b0f19fa);color:#eef2ff;animation:fade .3s ease-out}
      .card{max-width:420px;text-align:center;padding:36px}
      .card svg{width:64px;height:64px;stroke:#9db5ff;fill:none;stroke-width:1.4;margin-bottom:12px}
      h1{font-size:26px;font-weight:600;margin:0 0 10px}p{font-size:14px;line-height:1.6;color:#c4cde4;margin:0 0 4px}
      .row{display:flex;gap:10px;justify-content:center;margin-top:24px}
      button{font:inherit}.btn{height:38px;padding:0 18px;border-radius:19px;border:1px solid #ffffff38;background:transparent;color:#eef2ff;font-size:13px;font-weight:600;cursor:pointer}
      .btn.primary{background:#4f7cff;border-color:#4f7cff}.btn:hover{filter:brightness(1.12)}
      @keyframes in{from{opacity:0;transform:translateY(-3px)}}@keyframes fade{from{opacity:0}}
      @media (prefers-color-scheme:dark){.chip{background:#1f2533;color:#cfe0ff;border-color:#3a4560}.chip:hover{background:#28304a}}
    `;
    root.append(style);
    (document.body || document.documentElement).append(host);
    return root;
  }
  const svg = (paths, size = 24) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', `0 0 ${size} ${size}`); for (const d of paths) { const p = document.createElementNS('http://www.w3.org/2000/svg', 'path'); p.setAttribute('d', d); s.append(p); } return s; };
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

  /* ---------- link preview: Shift+click or long press ---------- */
  const linkOf = t => { const a = t?.closest?.('a[href]'); if (!a) return null; try { const u = new URL(a.href, location.href); return /^https?:$/.test(u.protocol) ? u.href : null; } catch { return null; } };
  let press = null, swallow = false;
  addEventListener('click', e => {
    if (swallow) { swallow = false; e.preventDefault(); e.stopImmediatePropagation(); return; }
    if (!cfg.peek || !e.isTrusted || !e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.button !== 0) return;
    const url = linkOf(e.target); if (!url) return;
    e.preventDefault(); e.stopImmediatePropagation(); post('page20-peek', url);
  }, true);
  const endPress = () => { if (!press) return; clearTimeout(press.timer); clearTimeout(press.show); press.ring?.remove(); press = null; };
  addEventListener('pointerdown', e => {
    endPress();
    if (!cfg.peek || !e.isTrusted || e.button !== 0 || e.pointerType !== 'mouse' || e.shiftKey || e.ctrlKey) return;
    const url = linkOf(e.target); if (!url) return;
    press = { x: e.clientX, y: e.clientY, url };
    press.show = setTimeout(() => {
      if (!press) return;
      const r = ui(); const ring = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); ring.setAttribute('class', 'ring'); ring.setAttribute('viewBox', '0 0 30 30');
      ring.innerHTML = '<circle class="bg" cx="15" cy="15" r="12"/><circle class="fg" cx="15" cy="15" r="12" transform="rotate(-90 15 15)"/>';
      ring.style.left = press.x + 'px'; ring.style.top = press.y + 'px'; r.append(ring); press.ring = ring;
      requestAnimationFrame(() => { const fg = ring.querySelector('.fg'); if (fg) fg.style.strokeDashoffset = '0'; });
    }, 200);
    press.timer = setTimeout(() => { if (!press) return; const url = press.url; endPress(); swallow = true; setTimeout(() => { swallow = false; }, 1500); post('page20-peek', url); }, 600);
  }, true);
  addEventListener('pointermove', e => { if (press && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 6) endPress(); }, true);
  for (const type of ['pointerup', 'pointercancel', 'scroll', 'dragstart', 'blur', 'keydown']) addEventListener(type, endPress, true);

  /* ---------- autofill ---------- */
  const words = {
    email: /e-?mail|correo|почт/i,
    phone: /phone|tel|telefon|móvil|movil|handy|телефон|mobile|komórk/i,
    given: /first.?name|given|imi[eę]|vorname|nombre(?!.*apell)|имя/i,
    family: /last.?name|family|surname|nazwisk|nachname|apellido|фамил/i,
    name: /full.?name|^name$|your.?name|imię i nazwisko|nombre completo|\bname\b|ФИО/i,
    company: /company|organi[sz]ation|firma|empresa|unternehmen|компан/i,
    street: /street|address|adres|ulica|calle|direcci|straße|strasse|улиц|адрес/i,
    city: /city|town|miasto|miejscow|ciudad|stadt|ort\b|город/i,
    postal: /zip|postal|post.?code|kod.?poczt|plz|código postal|индекс/i,
    region: /state|region|province|wojew|provincia|bundesland|област/i,
    country: /country|kraj|país|pais|land\b|стран/i
  };
  const AC = { email: 'email', tel: 'phone', 'tel-national': 'phone', name: 'name', 'given-name': 'given', 'family-name': 'family', organization: 'company', 'street-address': 'street', 'address-line1': 'street', 'address-level2': 'city', 'postal-code': 'postal', 'address-level1': 'region', country: 'country', 'country-name': 'country' };
  function kindOf(input) {
    if (!input || input.disabled || input.readOnly) return null;
    const type = (input.type || '').toLowerCase();
    if (['password', 'hidden', 'file', 'checkbox', 'radio', 'submit', 'button', 'image', 'reset', 'range', 'color', 'date', 'number', 'search'].includes(type)) return null;
    if (type === 'email') return 'email';
    if (type === 'tel') return 'phone';
    const ac = (input.getAttribute('autocomplete') || '').toLowerCase().split(/\s+/).pop();
    if (ac === 'off' || ac === 'one-time-code' || ac?.startsWith('cc-')) return null;
    if (AC[ac]) return AC[ac];
    const label = input.labels?.[0]?.textContent || '';
    const text = [input.name, input.id, input.getAttribute('placeholder'), input.getAttribute('aria-label'), label].filter(Boolean).join(' ').slice(0, 300);
    if (/card|karty|cvv|cvc|iban|pesel|password|hasło|login|user|search|szukaj|captcha|coupon|kupon/i.test(text)) return null;
    for (const key of ['email', 'phone', 'postal', 'given', 'family', 'company', 'country', 'region', 'city', 'street', 'name']) if (words[key].test(text)) return key;
    return null;
  }
  const visible = e => { const r = e.getBoundingClientRect(); const cs = getComputedStyle(e); return r.width > 4 && r.height > 4 && cs.visibility !== 'hidden' && cs.display !== 'none' && Number(cs.opacity) > 0.05; };
  let chip = null, chipFor = null, lastField = null;
  const hideChip = () => { chip?.remove(); chip = null; chipFor = null; };
  addEventListener('focusin', e => {
    if (!cfg.autofill || !e.isTrusted) return;
    const t = e.target;
    if (!(t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement)) { hideChip(); return; }
    const kind = kindOf(t);
    if (!kind || t.value) { hideChip(); return; }
    lastField = t;
    if (chipFor === t) return;
    hideChip();
    const r = t.getBoundingClientRect();
    chip = el('button', 'chip'); chip.title = T.fillTitle;
    chip.append(svg(['M4 6h16v12H4z', 'M8 10h4', 'M8 14h8']), document.createTextNode(T.fill));
    chip.style.left = Math.min(innerWidth - 110, Math.max(4, r.right - 96)) + 'px';
    chip.style.top = Math.min(innerHeight - 34, r.bottom + 4) + 'px';
    chip.addEventListener('pointerdown', ev => ev.preventDefault());
    chip.addEventListener('click', ev => {
      if (!ev.isTrusted) return;
      const rr = t.getBoundingClientRect();
      post('page20-autofill', { x: rr.left, bottom: rr.bottom });
      hideChip();
    });
    ui().append(chip); chipFor = t;
  }, true);
  addEventListener('focusout', () => setTimeout(() => { if (chipFor && document.activeElement !== chipFor) hideChip(); }, 150), true);
  addEventListener('scroll', hideChip, true);
  function setValue(e, value) {
    if (e instanceof HTMLSelectElement) {
      const v = String(value).toLowerCase();
      const opt = [...e.options].find(o => o.value.toLowerCase() === v || o.textContent.trim().toLowerCase() === v) || [...e.options].find(o => o.textContent.trim().toLowerCase().startsWith(v.slice(0, 4)));
      if (!opt) return false;
      e.value = opt.value;
    } else {
      const proto = e instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(proto, 'value').set.call(e, value);
    }
    e.dispatchEvent(new Event('input', { bubbles: true }));
    e.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  }
  function fill(p) {
    if (!p || typeof p !== 'object') return;
    const scope = lastField?.form || document;
    const [given, ...rest] = String(p.name || '').trim().split(/\s+/);
    const values = { ...p, given: given || '', family: rest.join(' ') };
    let count = 0;
    for (const e of scope.querySelectorAll('input,select,textarea')) {
      if (!visible(e) || e.value && e !== lastField) continue;
      const kind = kindOf(e); const v = kind && values[kind];
      if (v && setValue(e, v)) { count++; e.animate?.([{ backgroundColor: '#fff4b8' }, { backgroundColor: 'transparent' }], { duration: 900 }); }
    }
    window.__orbitTyped20 = { at: Date.now() };
    return count;
  }

  /* ---------- daily time limit ---------- */
  let limitBox = null;
  function limit(info) {
    if (limitBox?.isConnected) return;
    for (const m of document.querySelectorAll('video,audio')) { try { m.pause(); } catch {} }
    const box = el('div', 'limit'); const card = el('div', 'card');
    card.append(svg(['M7 3h10', 'M7 21h10', 'M8 3c0 5 8 5 8 9s-8 4-8 9', 'M16 3c0 5-8 5-8 9s8 4 8 9']));
    card.append(el('h1', '', T.limit), el('p', '', T.spent.replace('{host}', String(info?.host || location.hostname)).replace('{m}', String(info?.minutes || ''))), el('p', '', T.rest));
    const row = el('div', 'row'); const more = el('button', 'btn', T.more); const close = el('button', 'btn primary', T.close);
    more.onclick = e => { if (!e.isTrusted) return; post('page20-time-extra', true); box.remove(); limitBox = null; };
    close.onclick = e => { if (e.isTrusted) post('page20-time-close', true); };
    row.append(more, close); card.append(row); box.append(card);
    box.addEventListener('wheel', e => e.preventDefault(), { passive: false });
    ui().append(box); limitBox = box;
    const stop = setInterval(() => { if (!limitBox) return clearInterval(stop); for (const m of document.querySelectorAll('video,audio')) if (!m.paused) { try { m.pause(); } catch {} } }, 1000);
  }

  Object.defineProperty(window, '__orbitPage20', { value: Object.freeze({ fill, limit }) });
}
