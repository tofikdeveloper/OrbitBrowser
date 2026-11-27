// Orbit 0.24 — new screenshot editor (copies to the clipboard), Orbit-styled
// page prompts (dialogs, sign-in, opening apps, saving passwords), the
// passwords page and installing updates from GitHub.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const svg = (name) => `<svg aria-hidden="true"><use href="#i-${name}"/></svg>`;
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.setAttribute('aria-hidden', 'true'); s.append(u); return s; };
  const page = () => document.body.dataset.page;
  const hostOf = o => { try { return new URL(o).host; } catch { return o || ''; } };
  let state = null;

  /* ======================= screenshot editor ======================= */
  const ed = { base: null, cmds: [], redo: [], tool: 'arrow', color: '#ff4d5e', width: 'm', draft: null, sig: '', drawing: false, text: null, status: '' };
  const COLORS = ['#ff4d5e', '#ff9f1c', '#ffd60a', '#2ec27e', '#3a86ff', '#9b5de5', '#111111', '#ffffff'];
  const TOOLS = [
    ['pen', 'Pióro', 'P', '<path d="M4 20l4-1 11-11-3-3L5 16z"/><path d="M14 6l3 3"/>'],
    ['marker', 'Zakreślacz', 'H', '<path d="M9 15l-3 5h6l1-2"/><path d="M8 14l7-11 5 3-7 11z"/>'],
    ['rect', 'Ramka', 'R', '<rect x="4" y="6" width="16" height="12" rx="2"/>'],
    ['arrow', 'Strzałka', 'A', '<path d="M5 19L19 5"/><path d="M10 5h9v9"/>'],
    ['text', 'Tekst', 'T', '<path d="M5 6V4h14v2"/><path d="M12 4v16"/><path d="M9 20h6"/>'],
    ['pixel', 'Zamazanie', 'B', '<rect x="4" y="4" width="5" height="5"/><rect x="15" y="4" width="5" height="5"/><rect x="9.5" y="9.5" width="5" height="5"/><rect x="4" y="15" width="5" height="5"/><rect x="15" y="15" width="5" height="5"/>'],
    ['crop', 'Przytnij', 'C', '<path d="M7 3v14h14"/><path d="M3 7h14v14"/>']
  ];
  const ic = path => `<svg viewBox="0 0 24 24" aria-hidden="true">${path}</svg>`;

  function buildEditor() {
    const root = $('#page-capture-editor');
    if (!root || root.dataset.v25) return;
    root.dataset.v25 = '1';
    root.innerHTML = `<div class="cap25">
      <header class="cap25-bar" role="toolbar" aria-label="${t('Narzędzia adnotacji')}">
        <div class="cap25-title"><strong>${t('Edytor zrzutu')}</strong><span id="cap25-size"></span></div>
        <div class="cap25-group cap25-tools">${TOOLS.map(([id, label, key, path]) => `<button type="button" data-tool25="${id}" title="${t(label)} (${key})" aria-label="${t(label)}">${ic(path)}</button>`).join('')}</div>
        <div class="cap25-group cap25-colors">${COLORS.map(c => `<button type="button" data-color25="${c}" aria-label="${t('Kolor')} ${c}"></button>`).join('')}<label class="cap25-custom" title="${t('Własny kolor')}"><input type="color" id="cap25-color" value="#ff4d5e" aria-label="${t('Własny kolor')}"></label></div>
        <div class="cap25-group cap25-widths">${['s', 'm', 'l'].map(w => `<button type="button" data-width25="${w}" aria-label="${t(w === 's' ? 'Cienka linia' : w === 'm' ? 'Średnia linia' : 'Gruba linia')}"><i class="w-${w}"></i></button>`).join('')}</div>
        <div class="cap25-group"><button type="button" id="cap25-undo" title="${t('Cofnij')} (Ctrl+Z)" aria-label="${t('Cofnij')}">${ic('<path d="M9 14L4 9l5-5"/><path d="M4 9h11a5 5 0 010 10h-3"/>')}</button><button type="button" id="cap25-redo" title="${t('Ponów')} (Ctrl+Y)" aria-label="${t('Ponów')}">${ic('<path d="M15 14l5-5-5-5"/><path d="M20 9H9a5 5 0 000 10h3"/>')}</button></div>
        <span class="cap25-spacer"></span>
        <span id="cap25-status" class="cap25-status" role="status"></span>
        <button type="button" class="cap25-action" id="cap25-copy" title="Ctrl+C">${ic('<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 00-2-2H6a2 2 0 00-2 2v8a2 2 0 002 2h2"/>')}<span>${t('Kopiuj')}</span></button>
        <button type="button" class="cap25-action primary" id="cap25-save" title="Ctrl+S">${ic('<path d="M12 4v11"/><path d="M7 10l5 5 5-5"/><path d="M5 20h14"/>')}<span>${t('Zapisz PNG')}</span></button>
        <button type="button" class="cap25-close" id="cap25-close" aria-label="${t('Zamknij edytor')}" title="Esc">${ic('<path d="M6 6l12 12M18 6L6 18"/>')}</button>
      </header>
      <div class="cap25-stage" id="cap25-stage"><div class="cap25-frame" id="cap25-frame"><canvas id="cap25-canvas" aria-label="${t('Obraz do edycji')}"></canvas></div>
        <div class="cap25-crop-bar" id="cap25-crop-bar" hidden><button type="button" id="cap25-crop-cancel">${t('Anuluj')}</button><button type="button" class="primary" id="cap25-crop-apply">${t('Przytnij')}</button></div>
      </div>
      <canvas id="capture-canvas" hidden></canvas>
    </div>`;
    root.querySelectorAll('[data-tool25]').forEach(b => b.onclick = () => setTool(b.dataset.tool25));
    root.querySelectorAll('[data-color25]').forEach(b => { b.style.setProperty('--c', b.dataset.color25); b.onclick = () => setColor(b.dataset.color25); });
    root.querySelectorAll('[data-width25]').forEach(b => b.onclick = () => { ed.width = b.dataset.width25; syncBar(); });
    $('#cap25-color').oninput = e => setColor(e.target.value);
    $('#cap25-undo').onclick = undo; $('#cap25-redo').onclick = redo;
    $('#cap25-copy').onclick = copy; $('#cap25-save').onclick = save;
    $('#cap25-close').onclick = () => act('capture-cancel');
    $('#cap25-crop-apply').onclick = applyCrop;
    $('#cap25-crop-cancel').onclick = () => { ed.draft = null; $('#cap25-crop-bar').hidden = true; paint(); };
    const c = $('#cap25-canvas');
    c.addEventListener('pointerdown', down); c.addEventListener('pointermove', moveDraw); c.addEventListener('pointerup', up); c.addEventListener('pointercancel', () => { ed.drawing = false; if (ed.tool !== 'crop') ed.draft = null; paint(); });
    syncBar();
  }
  function setTool(tool) { commitText(); ed.tool = tool; if (tool !== 'crop') { $('#cap25-crop-bar').hidden = true; if (ed.draft?.tool === 'crop') ed.draft = null; } syncBar(); paint(); }
  function setColor(c) { ed.color = c; if (ed.text) { ed.text.input.style.color = c; ed.text.color = c; } syncBar(); }
  function syncBar() {
    document.querySelectorAll('[data-tool25]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.tool25 === ed.tool)));
    document.querySelectorAll('[data-color25]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.color25 === ed.color)));
    document.querySelectorAll('[data-width25]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.width25 === ed.width)));
    const custom = $('#cap25-color'); if (custom && !COLORS.includes(ed.color)) custom.value = ed.color;
    const undoB = $('#cap25-undo'), redoB = $('#cap25-redo'); if (undoB) undoB.disabled = !ed.cmds.length; if (redoB) redoB.disabled = !ed.redo.length;
    const c = $('#cap25-canvas'); if (c) c.dataset.tool = ed.tool;
    const crop = currentCrop(), size = $('#cap25-size');
    if (size && ed.base) size.textContent = crop ? `${Math.round(crop.w)} × ${Math.round(crop.h)}` : `${ed.base.naturalWidth} × ${ed.base.naturalHeight}`;
  }
  const lineWidth = c => Math.max(2, c.width / 700) * ({ s: 1, m: 1.9, l: 3.4 }[ed.width] || 1.9);
  const pt = (e, c) => { const r = c.getBoundingClientRect(); return { x: Math.max(0, Math.min(c.width, (e.clientX - r.left) * c.width / r.width)), y: Math.max(0, Math.min(c.height, (e.clientY - r.top) * c.height / r.height)) }; };
  const box = (a, b) => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) });
  const currentCrop = () => { for (let i = ed.cmds.length - 1; i >= 0; i--) if (ed.cmds[i].tool === 'crop') return ed.cmds[i].r; return null; };

  function down(e) {
    if (e.button !== 0 || !ed.base) return;
    const c = e.currentTarget; e.preventDefault();
    if (ed.text) { commitText(); return; }
    const p = pt(e, c);
    if (ed.tool === 'text') { startText(e, p); return; }
    ed.drawing = true; c.setPointerCapture(e.pointerId);
    ed.draft = { tool: ed.tool, color: ed.color, w: lineWidth(c), a: p, b: p, pts: [p] };
    if (ed.tool === 'crop') $('#cap25-crop-bar').hidden = true;
    paint();
  }
  function moveDraw(e) {
    if (!ed.drawing || !ed.draft) return;
    const p = pt(e, e.currentTarget);
    let b = p;
    if (e.shiftKey && ['rect', 'crop'].includes(ed.draft.tool)) { const s = Math.max(Math.abs(p.x - ed.draft.a.x), Math.abs(p.y - ed.draft.a.y)); b = { x: ed.draft.a.x + Math.sign(p.x - ed.draft.a.x) * s, y: ed.draft.a.y + Math.sign(p.y - ed.draft.a.y) * s }; }
    if (e.shiftKey && ed.draft.tool === 'marker') b = { x: p.x, y: ed.draft.a.y };
    ed.draft.b = b;
    if (ed.draft.pts.length < 4000) ed.draft.pts.push(b);
    paint();
  }
  function up(e) {
    if (!ed.drawing) return;
    ed.drawing = false;
    const c = e.currentTarget; if (c.hasPointerCapture(e.pointerId)) c.releasePointerCapture(e.pointerId);
    const d = ed.draft; if (!d) return;
    const r = box(d.a, d.b);
    if (d.tool === 'crop') {
      if (r.w >= 8 && r.h >= 8) { d.r = r; showCropBar(); } else ed.draft = null;
      paint(); return;
    }
    const tiny = ['rect', 'pixel'].includes(d.tool) ? r.w < 3 || r.h < 3 : d.tool === 'arrow' ? Math.hypot(d.b.x - d.a.x, d.b.y - d.a.y) < 6 : false;
    if (!tiny && ed.cmds.length < 300) { push(d); }
    ed.draft = null; paint();
  }
  function push(cmd) { ed.cmds.push(cmd); ed.redo = []; syncBar(); }
  function showCropBar() {
    const bar = $('#cap25-crop-bar'), c = $('#cap25-canvas'), stage = $('#cap25-stage'), d = ed.draft;
    if (!bar || !d?.r) return;
    const cr = c.getBoundingClientRect(), sr = stage.getBoundingClientRect(), k = cr.width / c.width;
    bar.hidden = false;
    const x = cr.left - sr.left + (d.r.x + d.r.w) * k, y = cr.top - sr.top + (d.r.y + d.r.h) * k + 8;
    bar.style.left = Math.max(8, Math.min(sr.width - bar.offsetWidth - 8, x - bar.offsetWidth)) + 'px';
    bar.style.top = Math.min(sr.height - bar.offsetHeight - 8, y) + 'px';
  }
  function applyCrop() { const d = ed.draft; if (d?.tool === 'crop' && d.r) push({ tool: 'crop', r: d.r }); ed.draft = null; $('#cap25-crop-bar').hidden = true; setTool('arrow'); }
  function undo() { commitText(); if (!ed.cmds.length) return; ed.redo.push(ed.cmds.pop()); syncBar(); paint(); }
  function redo() { if (!ed.redo.length) return; ed.cmds.push(ed.redo.pop()); syncBar(); paint(); }

  function startText(e, p) {
    const c = $('#cap25-canvas'), frame = $('#cap25-frame');
    const k = c.getBoundingClientRect().width / c.width;
    const size = Math.max(18, c.width / 48) * ({ s: .75, m: 1, l: 1.5 }[ed.width] || 1);
    const input = el('textarea', 'cap25-text'); input.rows = 1; input.maxLength = 300; input.spellcheck = false;
    input.setAttribute('aria-label', t('Tekst adnotacji'));
    Object.assign(input.style, { left: p.x * k + 'px', top: (p.y * k - size * k * .6) + 'px', fontSize: size * k + 'px', color: ed.color });
    frame.append(input);
    ed.text = { input, at: { x: p.x, y: p.y }, size, color: ed.color };
    const grow = () => { input.style.height = 'auto'; input.style.height = input.scrollHeight + 'px'; input.style.width = 'auto'; input.style.width = Math.max(40, input.scrollWidth + 6) + 'px'; };
    input.addEventListener('input', grow);
    input.addEventListener('keydown', ev => {
      if (ev.key === 'Enter' && !ev.shiftKey) { ev.preventDefault(); commitText(); }
      else if (ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); cancelText(); }
      ev.stopPropagation();
    });
    input.addEventListener('blur', () => setTimeout(commitText, 0));
    setTimeout(() => { input.focus(); grow(); }, 0);
  }
  function commitText() {
    const tx = ed.text; if (!tx) return;
    ed.text = null;
    const text = tx.input.value.replace(/\s+$/, '');
    tx.input.remove();
    if (text && ed.cmds.length < 300) push({ tool: 'text', at: { x: tx.at.x, y: tx.at.y + tx.size * .35 }, text, color: tx.color, size: tx.size });
    paint();
  }
  function cancelText() { const tx = ed.text; ed.text = null; tx?.input.remove(); paint(); }

  function draw(ctx, cmd, c) {
    ctx.save();
    ctx.strokeStyle = ctx.fillStyle = cmd.color; ctx.lineWidth = cmd.w; ctx.lineCap = 'round'; ctx.lineJoin = 'round';
    const r = cmd.a && cmd.b ? box(cmd.a, cmd.b) : null;
    if (cmd.tool === 'pen' || cmd.tool === 'marker') {
      if (cmd.tool === 'marker') { ctx.globalAlpha = .38; ctx.lineWidth = cmd.w * 5; ctx.lineCap = 'square'; ctx.globalCompositeOperation = 'multiply'; }
      ctx.beginPath(); cmd.pts.forEach((p, i) => i ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y));
      if (cmd.pts.length === 1) ctx.lineTo(cmd.pts[0].x + .1, cmd.pts[0].y);
      ctx.stroke();
    } else if (cmd.tool === 'rect' && r) {
      const rad = Math.min(cmd.w * 2.2, r.w / 2, r.h / 2);
      ctx.beginPath(); ctx.roundRect ? ctx.roundRect(r.x, r.y, r.w, r.h, rad) : ctx.rect(r.x, r.y, r.w, r.h); ctx.stroke();
    } else if (cmd.tool === 'arrow') {
      const { a, b } = cmd, ang = Math.atan2(b.y - a.y, b.x - a.x), head = Math.max(cmd.w * 4.2, 12), len = Math.hypot(b.x - a.x, b.y - a.y);
      const end = { x: b.x - Math.cos(ang) * Math.min(head * .8, len), y: b.y - Math.sin(ang) * Math.min(head * .8, len) };
      ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(end.x, end.y); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(b.x, b.y);
      ctx.lineTo(b.x - head * Math.cos(ang - .45), b.y - head * Math.sin(ang - .45));
      ctx.lineTo(b.x - head * Math.cos(ang + .45), b.y - head * Math.sin(ang + .45));
      ctx.closePath(); ctx.fill();
    } else if (cmd.tool === 'text') {
      ctx.font = `700 ${cmd.size}px "Segoe UI", sans-serif`; ctx.textBaseline = 'alphabetic';
      const light = /^#(f|e|d)/i.test(cmd.color) && cmd.color.length === 7 && parseInt(cmd.color.slice(1, 3), 16) > 200 && parseInt(cmd.color.slice(3, 5), 16) > 180;
      ctx.lineWidth = Math.max(2, cmd.size / 7); ctx.strokeStyle = light ? 'rgba(0,0,0,.55)' : 'rgba(255,255,255,.85)';
      cmd.text.split('\n').forEach((line, i) => { const y = cmd.at.y + i * cmd.size * 1.25; ctx.strokeText(line, cmd.at.x, y); ctx.fillText(line, cmd.at.x, y); });
    } else if (cmd.tool === 'pixel' && r && r.w >= 2 && r.h >= 2) {
      const cell = Math.max(6, Math.round(c.width / 110));
      const small = document.createElement('canvas'); small.width = Math.max(1, Math.ceil(r.w / cell)); small.height = Math.max(1, Math.ceil(r.h / cell));
      small.getContext('2d').drawImage(c, r.x, r.y, r.w, r.h, 0, 0, small.width, small.height);
      ctx.imageSmoothingEnabled = false; ctx.drawImage(small, 0, 0, small.width, small.height, r.x, r.y, r.w, r.h);
    }
    ctx.restore();
  }
  function renderCanvas(c, withCrop) {
    const ctx = c.getContext('2d');
    ctx.clearRect(0, 0, c.width, c.height); ctx.drawImage(ed.base, 0, 0);
    for (const cmd of ed.cmds) if (cmd.tool !== 'crop') draw(ctx, cmd, c);
    if (ed.draft && ed.draft.tool !== 'crop') draw(ctx, ed.draft, c);
    if (!withCrop) return;
    const pending = ed.draft?.tool === 'crop' ? (ed.draft.r || box(ed.draft.a, ed.draft.b)) : null;
    const r = pending || (ed.tool === 'crop' ? null : currentCrop());
    if (ed.tool === 'crop' && !pending && currentCrop()) { shade(ctx, c, currentCrop(), false); return; }
    if (r) shade(ctx, c, r, Boolean(pending));
  }
  function shade(ctx, c, r, edit) {
    ctx.save(); ctx.fillStyle = edit ? 'rgba(10,12,20,.55)' : 'rgba(10,12,20,.72)';
    ctx.beginPath(); ctx.rect(0, 0, c.width, c.height); ctx.rect(r.x, r.y, r.w, r.h); ctx.fill('evenodd');
    ctx.strokeStyle = '#fff'; ctx.lineWidth = Math.max(1.5, c.width / 900); ctx.setLineDash(edit ? [c.width / 160, c.width / 240] : []); ctx.strokeRect(r.x, r.y, r.w, r.h);
    ctx.restore();
  }
  function paint() { const c = $('#cap25-canvas'); if (!c || !ed.base) return; renderCanvas(c, true); syncBar(); }
  function exportPng() {
    if (!ed.base) return null;
    commitText();
    const full = document.createElement('canvas'); full.width = ed.base.naturalWidth; full.height = ed.base.naturalHeight;
    const keep = ed.draft; ed.draft = null; renderCanvas(full, false); ed.draft = keep;
    const r = currentCrop(); if (!r) return full.toDataURL('image/png');
    const out = document.createElement('canvas'); out.width = Math.max(1, Math.round(r.w)); out.height = Math.max(1, Math.round(r.h));
    out.getContext('2d').drawImage(full, r.x, r.y, r.w, r.h, 0, 0, out.width, out.height);
    return out.toDataURL('image/png');
  }
  let statusTimer;
  function flashStatus(text, ok = true) { const s = $('#cap25-status'); if (!s) return; s.textContent = text; s.classList.toggle('bad', !ok); s.classList.add('show'); clearTimeout(statusTimer); statusTimer = setTimeout(() => s.classList.remove('show'), 2400); }
  async function copy() {
    const data = exportPng(); if (!data) return;
    try { await act('capture-copy', { data }); flashStatus('✓ ' + t('Skopiowano do schowka')); } catch { flashStatus(t('Nie udało się skopiować zrzutu.'), false); }
  }
  async function save() {
    const data = exportPng(); if (!data) return;
    flashStatus(t('Zapisywanie…'));
    try { await act('capture-save', { data }); $('#cap25-status')?.classList.remove('show'); } catch { flashStatus(t('Nie udało się zapisać zrzutu.'), false); }
  }
  function editor(s) {
    buildEditor();
    const v = s.tools?.capture?.version;
    if (!v) { releaseEditor(); return; }
    const sig = 'v' + v;
    if (sig === ed.sig) return;
    ed.sig = sig; ed.cmds = []; ed.redo = []; ed.draft = null; cancelText();
    const img = new Image(); img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (ed.sig !== sig) return;
      ed.base = img; const c = $('#cap25-canvas'); c.width = img.naturalWidth; c.height = img.naturalHeight;
      $('#cap25-stage').style.setProperty('--ratio', img.naturalWidth / img.naturalHeight);
      paint();
      if (s.x25?.copyCaptures !== false) flashStatus('✓ ' + t('Zrzut jest już w schowku'));
    };
    img.src = `https://orbit.assets/memory/capture-current?v=${v}`;
  }
  function releaseEditor() {
    if (!ed.base && !ed.sig) return;
    cancelText(); ed.base = null; ed.cmds = []; ed.redo = []; ed.draft = null; ed.sig = '';
    const c = $('#cap25-canvas'); if (c) { c.width = 1; c.height = 1; }
  }
  const release = window.OrbitCaptureRelease;
  // the old editor code may ask for this while the editor is opening: only a
  // closed editor (or a dropped screenshot) frees the picture
  // (Orbit itself passes true when the panel closes or changes page)
  window.OrbitCaptureRelease = (...a) => { if (a[0] === true || page() !== 'capture-editor' || !state?.tools?.capture?.version) releaseEditor(); return release?.(...a); };

  function toast(s) {
    const root = $('#page-capture-toast'); if (!root) return;
    let pill = $('#cap25-toast-pill');
    if (!pill) { pill = el('span', 'cap25-pill'); pill.id = 'cap25-toast-pill'; root.append(pill); }
    const fresh = s.x25?.copiedAt != null && s.x25.copiedAt < 9000 && s.x25?.copyCaptures !== false;
    pill.textContent = '✓ ' + t('Skopiowano do schowka');
    pill.hidden = !fresh;
  }

  /* ======================= page prompts ======================= */
  let promptSig = '';
  function prompt(s) {
    const root = $('#page-prompt25'); if (!root) return;
    const p = s.x25?.prompt;
    const key = (p ? p.id : 'none') + document.documentElement.lang;
    if (key === promptSig) return; promptSig = key;
    if (!p) { root.replaceChildren(); return; }
    const host = hostOf(p.origin) || t('Ta strona');
    const box = el('form', 'q25 q25-' + p.kind); box.noValidate = true;
    const answer = v => act('prompt25-answer', { id: p.id, ...v });
    const head = el('div', 'q25-head');
    const icon = el('span', 'q25-icon');
    const title = el('div', 'q25-title');
    const hostEl = el('strong', '', host); hostEl.dataset.userContent = 'true';
    const buttons = el('div', 'q25-buttons');
    const btn = (label, cls, fn) => { const b = el('button', cls, t(label)); b.type = cls.includes('q25-ok') ? 'submit' : 'button'; if (fn) b.onclick = fn; buttons.append(b); return b; };
    let ok, focus, block;
    if (['alert', 'confirm', 'prompt'].includes(p.kind)) {
      icon.append(glyph('info'));
      title.append(hostEl, el('span', '', t('pisze:')));
      head.append(icon, title);
      const msg = el('div', 'q25-message', p.message || ''); msg.dataset.userContent = 'true';
      box.append(head, msg);
      let input;
      if (p.kind === 'prompt') { input = el('input', 'q25-input'); input.value = p.text || ''; input.setAttribute('aria-label', t('Odpowiedź')); box.append(input); focus = input; }
      const quiet = el('label', 'q25-check'); block = el('input'); block.type = 'checkbox'; quiet.append(block, el('span', '', t('Nie pozwalaj tej stronie otwierać kolejnych okien')));
      box.append(quiet);
      if (p.kind !== 'alert') btn('Anuluj', 'q25-cancel', () => answer({ ok: false, block: block.checked }));
      ok = btn('OK', 'q25-ok');
      box.onsubmit = e => { e.preventDefault(); answer({ ok: true, text: input ? input.value : undefined, block: block.checked }); };
      box.dataset.cancel = p.kind === 'alert' ? 'ok' : 'cancel';
    } else if (p.kind === 'leave') {
      icon.append(glyph('info'));
      title.append(el('b', '', t('Opuścić stronę?')));
      head.append(icon, title);
      const msg = el('p', 'q25-lead', t('Wprowadzone zmiany mogą nie zostać zapisane.'));
      box.append(head, msg);
      btn('Zostań', 'q25-cancel', () => answer({ ok: false }));
      ok = btn('Opuść', 'q25-ok danger');
      box.onsubmit = e => { e.preventDefault(); answer({ ok: true }); };
    } else if (p.kind === 'auth') {
      icon.append(glyph('lock'));
      title.append(el('b', '', t('Zaloguj się')), hostEl);
      head.append(icon, title);
      box.append(head);
      if (p.realm) { const realm = el('p', 'q25-lead', t('Witryna prosi o dane logowania: {realm}').replace('{realm}', p.realm)); realm.dataset.userContent = 'true'; box.append(realm); }
      if (String(p.origin).startsWith('http:')) box.append(el('p', 'q25-warn', t('Połączenie z tą witryną nie jest prywatne.')));
      const user = el('input', 'q25-input'); user.autocomplete = 'username'; user.placeholder = t('Nazwa użytkownika'); user.setAttribute('aria-label', t('Nazwa użytkownika'));
      const pass = el('input', 'q25-input'); pass.type = 'password'; pass.autocomplete = 'current-password'; pass.placeholder = t('Hasło'); pass.setAttribute('aria-label', t('Hasło'));
      box.append(user, pass); focus = user;
      btn('Anuluj', 'q25-cancel', () => answer({ ok: false }));
      ok = btn('Zaloguj się', 'q25-ok');
      box.onsubmit = e => { e.preventDefault(); answer({ ok: true, user: user.value, pass: pass.value }); pass.value = ''; };
    } else if (p.kind === 'external') {
      icon.append(glyph('external'));
      title.append(el('b', '', t('Otworzyć aplikację?')));
      head.append(icon, title);
      const msg = el('p', 'q25-lead'); msg.append(hostEl, document.createTextNode(' ' + t('chce otworzyć aplikację dla linków') + ' '), el('code', '', (p.scheme || '') + ':'));
      const remember = el('label', 'q25-check'), r = el('input'); r.type = 'checkbox'; remember.append(r, el('span', '', t('Zawsze zezwalaj tej stronie na otwieranie takich linków')));
      box.append(head, msg, remember);
      btn('Anuluj', 'q25-cancel', () => answer({ ok: false }));
      ok = btn('Otwórz aplikację', 'q25-ok');
      box.onsubmit = e => { e.preventDefault(); answer({ ok: true, remember: r.checked }); };
    } else if (p.kind === 'password') {
      icon.append(glyph('lock'));
      title.append(el('b', '', t(p.update ? 'Zaktualizować hasło?' : 'Zapisać hasło?')), hostEl);
      head.append(icon, title);
      const close = el('button', 'q25-x'); close.type = 'button'; close.setAttribute('aria-label', t('Nie teraz')); close.append(glyph('close')); close.onclick = () => answer({ ok: false });
      head.append(close);
      const fields = el('div', 'q25-fields');
      const user = el('input', 'q25-input'); user.value = p.user || ''; user.placeholder = t('Nazwa użytkownika'); user.setAttribute('aria-label', t('Nazwa użytkownika')); user.dataset.userContent = 'true';
      const dots = el('div', 'q25-dots', '••••••••••'); dots.setAttribute('aria-label', t('Hasło'));
      fields.append(user, dots);
      box.append(head, fields, el('p', 'q25-note', t('Hasło zostanie zaszyfrowane i zapisane tylko na tym komputerze.')));
      const never = el('button', 'q25-link', t('Nigdy dla tej strony')); never.type = 'button'; never.onclick = () => answer({ ok: false, never: true });
      buttons.append(never);
      btn('Nie teraz', 'q25-cancel', () => answer({ ok: false }));
      ok = btn(p.update ? 'Aktualizuj' : 'Zapisz', 'q25-ok');
      box.onsubmit = e => { e.preventDefault(); answer({ ok: true, user: user.value }); };
    }
    box.append(buttons);
    root.replaceChildren(box);
    setTimeout(() => (focus || ok)?.focus(), 0);
  }
  function escapePrompt() {
    const box = $('#page-prompt25 .q25'); if (!box) return;
    const id = state?.x25?.prompt?.id; if (!id) return;
    act('prompt25-answer', { id, ok: box.dataset.cancel === 'ok' });
  }

  /* ======================= passwords page ======================= */
  let pwBuilt = false, pwSig = '', pwQuery = '', pwEditing = null, pwClearArmed = 0;
  function buildPasswords() {
    const root = $('#page-passwords'); if (!root || pwBuilt) return;
    pwBuilt = true;
    root.innerHTML = `<div class="page-heading"><div><h1>${t('Hasła')}</h1><p class="page-lead">${t('Hasła zapisane w Orbit. Są zaszyfrowane Twoim kontem Windows i nie opuszczają tego komputera.')}</p></div></div>
      <div class="settings-card pw25-top"><div class="setting-row"><div><h3>${t('Proponuj zapisywanie haseł')}</h3><p>${t('Po zalogowaniu Orbit zapyta, czy zapamiętać hasło, i uzupełni je następnym razem.')}</p></div><button class="switch" role="switch" id="pw25-enabled" aria-label="${t('Proponuj zapisywanie haseł')}"><span></span></button></div></div>
      <div class="settings-card"><div class="pw25-tools"><label class="pw25-search">${svg('search')}<input id="pw25-search" type="search" placeholder="${t('Szukaj haseł')}" aria-label="${t('Szukaj haseł')}"></label><span id="pw25-count" class="x18-hint"></span><button class="button secondary" type="button" id="pw25-clear">${svg('trash')}<span>${t('Usuń wszystkie')}</span></button></div>
      <div id="pw25-list" class="pw25-list" role="list"></div><p id="pw25-empty" class="pw25-empty" hidden></p></div>
      <div class="settings-card" id="pw25-never-card" hidden><h2>${t('Nigdy nie zapisuj')}</h2><div id="pw25-never" class="pw25-never"></div></div>`;
    $('#pw25-enabled').onclick = e => act('preferences', { savePasswords: e.currentTarget.getAttribute('aria-checked') !== 'true' });
    $('#pw25-search').oninput = e => { pwQuery = e.target.value.trim().toLowerCase(); pwSig = ''; passwords(state); };
    $('#pw25-clear').onclick = e => {
      const b = e.currentTarget;
      if (Date.now() - pwClearArmed < 4000) { pwClearArmed = 0; act('pw25-clear'); b.querySelector('span').textContent = t('Usuń wszystkie'); b.classList.remove('danger'); return; }
      pwClearArmed = Date.now(); b.querySelector('span').textContent = t('Kliknij ponownie, aby usunąć'); b.classList.add('danger');
      setTimeout(() => { if (Date.now() - pwClearArmed >= 4000) { b.querySelector('span').textContent = t('Usuń wszystkie'); b.classList.remove('danger'); } }, 4100);
    };
  }
  function passwords(s) {
    buildPasswords();
    const x = s?.x25; if (!x || !x.logins) return;
    $('#pw25-enabled')?.setAttribute('aria-checked', String(x.enabled !== false));
    const key = JSON.stringify([x.logins, x.never, x.revealed, pwQuery, pwEditing, document.documentElement.lang]);
    if (key === pwSig) return; pwSig = key;
    const items = x.logins.filter(l => !pwQuery || l.host.toLowerCase().includes(pwQuery) || l.user.toLowerCase().includes(pwQuery));
    const list = $('#pw25-list'); list.replaceChildren();
    $('#pw25-count').textContent = x.logins.length ? t('Zapisane: {n}').replace('{n}', x.logins.length) : '';
    $('#pw25-clear').hidden = !x.logins.length;
    for (const l of items) {
      const row = el('div', 'pw25-row'); row.setAttribute('role', 'listitem');
      const fav = el('span', 'bookmark-favicon pw25-fav'); window.OrbitFavicon?.set(fav, l.origin);
      const site = el('div', 'pw25-site'); const h = el('b', '', l.host); h.dataset.userContent = 'true'; const u = el('span', '', l.user || t('(bez nazwy użytkownika)')); u.dataset.userContent = 'true'; site.append(h, u);
      const shown = x.revealed && x.revealed.id === l.id;
      const secret = el('span', 'pw25-secret' + (shown ? ' shown' : ''), shown ? x.revealed.text : '••••••••'); if (shown) secret.dataset.userContent = 'true';
      const tools = el('div', 'pw25-actions');
      const mk = (icon, label, fn, cls = '') => { const b = el('button', 'pw25-icon ' + cls); b.type = 'button'; b.title = t(label); b.setAttribute('aria-label', t(label)); b.append(glyph(icon)); b.onclick = fn; tools.append(b); return b; };
      mk(shown ? 'eye-off' : 'eye', shown ? 'Ukryj hasło' : 'Pokaż hasło', () => act('pw25-reveal', l.id));
      mk('copy', 'Kopiuj hasło', () => act('pw25-copy', l.id));
      mk('edit', 'Edytuj', () => { pwEditing = pwEditing === l.id ? null : l.id; pwSig = ''; passwords(state); });
      mk('trash', 'Usuń', () => act('pw25-delete', l.id), 'danger');
      row.append(fav, site, secret, tools);
      list.append(row);
      if (pwEditing === l.id) {
        const form = el('form', 'pw25-edit');
        const user = el('input', 'q25-input'); user.value = l.user; user.setAttribute('aria-label', t('Nazwa użytkownika')); user.placeholder = t('Nazwa użytkownika');
        const pass = el('input', 'q25-input'); pass.type = 'password'; pass.placeholder = t('Nowe hasło (zostaw puste, aby nie zmieniać)'); pass.setAttribute('aria-label', t('Nowe hasło'));
        const saveB = el('button', 'button primary', t('Zapisz')); saveB.type = 'submit';
        const cancelB = el('button', 'button secondary', t('Anuluj')); cancelB.type = 'button'; cancelB.onclick = () => { pwEditing = null; pwSig = ''; passwords(state); };
        form.append(user, pass, cancelB, saveB);
        form.onsubmit = e => { e.preventDefault(); act('pw25-edit', { id: l.id, user: user.value, pass: pass.value }); pass.value = ''; pwEditing = null; };
        list.append(form);
        setTimeout(() => user.focus(), 0);
      }
    }
    const empty = $('#pw25-empty');
    empty.hidden = items.length > 0;
    empty.textContent = x.logins.length ? t('Brak haseł pasujących do wyszukiwania.') : t('Nie masz jeszcze zapisanych haseł. Zaloguj się na stronie, a Orbit zaproponuje zapisanie hasła.');
    const never = $('#pw25-never'); never.replaceChildren();
    $('#pw25-never-card').hidden = !x.never?.length;
    for (const o of x.never || []) {
      const row = el('div', 'pw25-never-row'); const h = el('span', '', hostOf(o)); h.dataset.userContent = 'true';
      const b = el('button', 'button secondary', t('Usuń z listy')); b.type = 'button'; b.onclick = () => act('pw25-delete', { never: o });
      row.append(h, b); never.append(row);
    }
  }

  /* ======================= settings ======================= */
  function settings(s) {
    const anchor = $('#s21-passwords')?.closest('.setting-row');
    if (anchor && !$('#s25-passwords')) {
      const row = el('div', 'setting-row'); row.id = 's25-passwords';
      row.innerHTML = `<div><h3>${t('Zapisane hasła')}</h3><p>${t('Przeglądaj, kopiuj, edytuj i usuwaj hasła zapisane w Orbit.')}</p></div><a class="button secondary" href="orbit://passwords">${t('Zarządzaj hasłami')}</a>`;
      const ext = el('div', 'setting-row'); ext.id = 's25-external';
      ext.innerHTML = `<div><h3>${t('Otwieranie aplikacji')}</h3><p>${t('Strony, którym pozwolono otwierać aplikacje (np. Zoom, Spotify) bez pytania.')}</p></div><button class="button secondary" type="button" id="s25-external-clear">${t('Zapomnij zgody')}</button>`;
      anchor.after(row, ext);
      $('#s25-external-clear').onclick = e => { act('x25-preferences', { externalClear: true }); e.currentTarget.textContent = t('Gotowe — Orbit znowu zapyta'); e.currentTarget.disabled = true; };
    }
    const card = [...document.querySelectorAll('#tabs-settings .settings-card')].find(c => c.querySelector('a[href="orbit://tools"]'));
    if (card && !$('#s25-copy')) {
      const row = el('div', 'setting-row'); row.id = 's25-copy-row';
      row.innerHTML = `<div><h3>${t('Kopiuj zrzuty do schowka')}</h3><p>${t('Każdy nowy zrzut ekranu od razu trafia do schowka — wystarczy Ctrl+V.')}</p></div><button class="switch" role="switch" id="s25-copy" aria-label="${t('Kopiuj zrzuty do schowka')}"><span></span></button>`;
      const wrap = el('div', 'settings-card s25-card'); wrap.append(row); card.after(wrap);
      $('#s25-copy').onclick = e => act('x25-preferences', { copyCaptures: e.currentTarget.getAttribute('aria-checked') !== 'true' });
    }
    $('#s25-copy')?.setAttribute('aria-checked', String(s.x25?.copyCaptures !== false));
  }

  /* ======================= updates ======================= */
  function updates(s) {
    const anchor = $('#updates-release16'); if (!anchor) return;
    let box = $('#u25');
    if (!box) {
      box = el('div', 'u25'); box.id = 'u25';
      box.innerHTML = `<button id="u25-install" class="button primary" type="button">${svg('download')}<span>${t('Pobierz i zainstaluj')}</span></button><div class="u25-progress" id="u25-progress" hidden><i></i></div><p id="u25-text" class="x16-hint" role="status"></p>`;
      anchor.before(box);
      $('#u25-install').onclick = () => act('update25-install');
    }
    const u = s.experience?.updates || {}, x = s.x25 || {}, up = x.update || {};
    const available = u.status === 'available';
    const button = $('#u25-install'), bar = $('#u25-progress'), text = $('#u25-text');
    const busy = ['downloading', 'ready', 'installing'].includes(up.status);
    box.hidden = !available && !busy && up.status !== 'error';
    button.hidden = busy || !available || !u.asset || x.installed === false;
    bar.hidden = up.status !== 'downloading';
    if (up.status === 'downloading') {
      const pct = x.size ? Math.min(100, Math.round(x.progress * 100 / x.size)) : 0;
      bar.firstChild.style.width = pct + '%';
      text.textContent = t('Pobieranie aktualizacji… {p}%').replace('{p}', pct);
    } else if (up.status === 'ready' || up.status === 'installing') {
      text.textContent = t('Instalowanie — Orbit za chwilę uruchomi się ponownie z nową wersją.');
    } else if (up.status === 'error') {
      text.textContent = up.error || t('Nie udało się zainstalować aktualizacji.');
      button.hidden = !available || !u.asset;
    } else if (available && !u.asset) {
      text.textContent = t('To wydanie nie ma jeszcze instalatora.');
    } else if (available && x.installed === false) {
      text.textContent = t('Ta kopia Orbit nie była instalowana instalatorem — pobierz nową wersję ze strony wydania.');
    } else if (available) {
      text.textContent = t('Orbit pobierze nową wersję, zainstaluje ją i uruchomi się ponownie.');
    } else text.textContent = '';
  }

  /* ======================= wiring ======================= */
  function render(s) {
    if (!s) return;
    state = s;
    const p = page();
    try {
      if (p === 'capture-editor') editor(s); else releaseEditor();
      if (p === 'capture-toast') toast(s);
      else if (p === 'prompt25') prompt(s);
      else if (p === 'passwords') passwords(s);
      else if (p === 'settings') settings(s);
      else if (p === 'updates' || p === 'about') updates(s);
    } catch (e) { console.error('features25', e); }
  }
  const route = window.__orbitRoute;
  // a page opens already finished, like in other browsers: no fade of the
  // background, the sections or the switches while it gets its data
  let instantTimer;
  const instant = () => { document.documentElement.dataset.instant25 = ''; clearTimeout(instantTimer); instantTimer = setTimeout(() => delete document.documentElement.dataset.instant25, 400); };
  instant();
  if (typeof route === 'function') window.__orbitRoute = (...args) => { instant(); const r = route(...args); promptSig = ''; pwSig = ''; if (args[0] !== 'capture-editor') releaseEditor(); if (args[3]) render(args[3]); return r; };
  api.onState(render);
  addEventListener('keydown', e => {
    const p = page();
    if (p === 'prompt25' && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); escapePrompt(); return; }
    if (p !== 'capture-editor' || !ed.base) return;
    if (e.target.closest?.('.cap25-text')) return;
    const k = e.key.toLowerCase();
    const stop = () => { e.preventDefault(); e.stopPropagation(); };
    if (e.ctrlKey && !e.altKey) {
      if (k === 'z' && !e.shiftKey) { stop(); undo(); }
      else if (k === 'y' || (k === 'z' && e.shiftKey)) { stop(); redo(); }
      else if (k === 'c') { stop(); copy(); }
      else if (k === 's') { stop(); save(); }
      return;
    }
    if (e.key === 'Escape') {
      if (ed.draft?.tool === 'crop') { stop(); ed.draft = null; $('#cap25-crop-bar').hidden = true; paint(); return; }
      stop(); act('capture-cancel'); return;
    }
    if (e.key === 'Enter' && ed.draft?.tool === 'crop' && ed.draft.r) { stop(); applyCrop(); return; }
    if (e.altKey || e.metaKey || e.target.matches?.('input')) return;
    const tool = TOOLS.find(x => x[2].toLowerCase() === k);
    if (tool) { stop(); setTool(tool[0]); }
  }, true);
  addEventListener('resize', () => { if (ed.draft?.tool === 'crop' && ed.draft.r) showCropBar(); if (ed.text) commitText(); });
})();
