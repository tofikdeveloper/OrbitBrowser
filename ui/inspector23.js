// Orbit Inspector 0.23 — Orbit's own page tools built on the DevTools protocol.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const $$ = s => [...document.querySelectorAll(s)];
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined && text !== null) n.textContent = text; return n; };
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#g-' + name); s.append(u); return s; };
  const fmtBytes = n => n == null || n < 0 ? '–' : n < 1024 ? n + ' B' : n < 1048576 ? (n / 1024).toFixed(1) + ' kB' : (n / 1048576).toFixed(1) + ' MB';
  const fmtMs = ms => ms == null || !isFinite(ms) ? '–' : ms < 1000 ? Math.round(ms) + ' ms' : (ms / 1000).toFixed(2) + ' s';
  const HL = { showInfo: true, showStyles: true, contentColor: { r: 111, g: 168, b: 220, a: .55 }, paddingColor: { r: 147, g: 196, b: 125, a: .45 }, borderColor: { r: 255, g: 229, b: 153, a: .6 }, marginColor: { r: 246, g: 178, b: 107, a: .45 } };

  /* ---------- protocol ---------- */
  let tab = null, url = '', seq = 0, gen = 0;
  const waiting = new Map();
  function send(method, params = {}) {
    if (tab == null) return Promise.reject(new Error('detached'));
    return new Promise((resolve, reject) => {
      const req = ++seq;
      const timer = setTimeout(() => { if (waiting.delete(req)) reject(new Error('timeout')); }, 20000);
      waiting.set(req, { resolve, reject, timer, tab });
      api.action('cdp23', { method, params, req }).catch(() => {});
    });
  }
  const quiet = (m, p) => send(m, p).catch(() => null);
  const handlers = {};
  const on = (name, fn) => { (handlers[name] ||= []).push(fn); };
  const EVENTS = ['Runtime.consoleAPICalled', 'Runtime.exceptionThrown', 'Runtime.executionContextsCleared', 'Log.entryAdded',
    'Network.requestWillBeSent', 'Network.responseReceived', 'Network.loadingFinished', 'Network.loadingFailed', 'Network.dataReceived',
    'Overlay.inspectNodeRequested', 'Overlay.inspectModeCanceled', 'DOM.documentUpdated', 'DOM.setChildNodes', 'DOM.childNodeInserted', 'DOM.childNodeRemoved',
    'DOM.childNodeCountUpdated', 'DOM.attributeModified', 'DOM.attributeRemoved', 'DOM.characterDataModified', 'Page.frameNavigated', 'Page.loadEventFired'];

  window.__orbitInspector23 = msg => {
    if (!msg || typeof msg !== 'object') return;
    if (msg.type === 'result') {
      const w = waiting.get(msg.req); if (!w) return;
      waiting.delete(msg.req); clearTimeout(w.timer);
      if (w.tab !== tab) return w.reject(new Error('detached'));
      msg.error ? w.reject(new Error(String(msg.error))) : w.resolve(msg.result || {});
    } else if (msg.type === 'event') {
      if (msg.tab !== tab) return;
      for (const fn of handlers[msg.method] || []) { try { fn(msg.params || {}); } catch (e) { console.warn(e); } }
    } else if (msg.type === 'attach') attach(msg);
    else if (msg.type === 'detach') detach();
    else if (msg.type === 'mode' && msg.mode === 'inspect') { show('elements'); pick(true); }
    else if (msg.type === 'mode' && msg.mode === 'context') { show('elements'); revealContext(); }
  };

  async function attach(msg) {
    const same = tab === msg.tab;
    tab = msg.tab; url = msg.url || ''; gen++;
    $('#empty').hidden = true;
    if (!same) { resetConsole(); resetNetwork(); }
    api.action('cdp23-listen', { events: EVENTS }).catch(() => {});
    const g = gen;
    await Promise.all(['Runtime.enable', 'Log.enable', 'Page.enable', 'DOM.enable', 'Overlay.enable'].map(m => quiet(m)));
    if (g !== gen) return;
    quiet('CSS.enable');
    quiet('Network.enable', { maxPostDataSize: 65536 });
    quiet('Page.getFrameTree').then(r => { if (r?.frameTree?.frame?.id) mainFrame = r.frameTree.frame.id; });
    docReady = loadDocument();
    if (msg.mode === 'console') show('console');
    else if (msg.mode === 'inspect') { show('elements'); pick(true); }
    else if (msg.mode === 'context') { show('elements'); docReady.then(revealContext); }
    else if (msg.mode === 'elements') show('elements');
    else show(current);
  }
  function detach() {
    tab = null; gen++; pick(false);
    for (const [, w] of waiting) { clearTimeout(w.timer); w.reject(new Error('detached')); }
    waiting.clear();
    $('#empty').hidden = false;
  }

  /* ---------- tabs ---------- */
  let current = 'elements';
  function show(name) {
    current = name;
    for (const b of $$('.tabs button')) b.setAttribute('aria-selected', String(b.dataset.pane === name));
    for (const p of $$('.pane')) p.hidden = p.id !== 'pane-' + name;
    if (name === 'console') setTimeout(() => { $('#console-in').focus(); scrollConsole(true); }, 0);
    if (name === 'application') loadStore();
    if (name === 'performance') startPerf(); else stopPerf();
    if (name === 'network') renderNet();
  }
  for (const b of $$('.tabs button')) b.addEventListener('click', () => show(b.dataset.pane));
  $('#edge').addEventListener('click', () => api.action('devtools-edge'));

  /* ---------- elements ---------- */
  const nodes = new Map(); // nodeId -> node (with parentId)
  const expanded = new Set();
  let root = null, selected = null, picking = false, sideTab = 'styles', renderQueued = false, docReady = Promise.resolve();
  async function revealContext() {
    await docReady;
    const r = await quiet('Runtime.evaluate', { expression: 'window.__orbitCtx23', objectGroup: 'inspect23' });
    const objectId = r?.result?.objectId; if (!objectId) return;
    const n = await quiet('DOM.requestNode', { objectId });
    quiet('Runtime.releaseObjectGroup', { objectGroup: 'inspect23' });
    let id = n?.nodeId; if (!id) return;
    // text nodes: select their element
    for (let i = 0; i < 3 && nodes.get(id)?.nodeType === 3; i++) id = nodes.get(id).parentId;
    setTimeout(() => select(id, true), 30);
  }
  function index(node, parentId) {
    node.parentId = parentId;
    nodes.set(node.nodeId, node);
    for (const c of node.children || []) index(c, node.nodeId);
    if (node.contentDocument) index(node.contentDocument, node.nodeId);
    for (const c of node.shadowRoots || []) index(c, node.nodeId);
  }
  async function loadDocument() {
    const g = gen;
    const r = await quiet('DOM.getDocument', { depth: 3 });
    if (!r || g !== gen) return;
    nodes.clear(); root = r.root; index(root, 0);
    const html = (root.children || []).find(n => n.nodeType === 1);
    if (html) { expanded.add(html.nodeId); const body = (html.children || []).find(n => n.localName === 'body'); if (body) expanded.add(body.nodeId); }
    if (selected && !nodes.has(selected)) selected = null;
    if (!selected) selected = (html?.children || []).find(n => n.localName === 'body')?.nodeId || html?.nodeId || null;
    renderTree(); renderSide();
  }
  function kids(node) {
    const list = [...(node.children || [])];
    if (node.contentDocument) list.push(node.contentDocument);
    return list;
  }
  const hasKids = n => (n.childNodeCount || 0) > 0 || (n.children || []).length > 0 || !!n.contentDocument;
  function scheduleTree() { if (renderQueued) return; renderQueued = true; requestAnimationFrame(() => { renderQueued = false; renderTree(); }); }
  function openTag(node, box) {
    box.append(el('span', 't-dim', '<'), el('span', 't-tag', node.localName || node.nodeName.toLowerCase()));
    const a = node.attributes || [];
    for (let i = 0; i < a.length; i += 2) {
      box.append(' ', el('span', 't-attr', a[i]));
      if (a[i + 1] !== '') { box.append(el('span', 't-dim', '="')); const v = a[i + 1]; box.append(el('span', 't-val', v.length > 120 ? v.slice(0, 120) + '…' : v)); box.append(el('span', 't-dim', '"')); }
    }
    box.append(el('span', 't-dim', '>'));
  }
  const VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr']);
  function renderTree() {
    const box = $('#tree'); if (!box) return;
    const scroll = box.scrollTop;
    box.textContent = '';
    if (!root) return;
    const frag = document.createDocumentFragment();
    let count = 0;
    const walk = (node, depth) => {
      if (count > 4000) return;
      for (const n of kids(node)) {
        if (n.nodeType === 3 && !n.nodeValue.trim()) continue;
        count++;
        const row = el('div', 'row'); row.dataset.id = n.nodeId; row.setAttribute('role', 'treeitem');
        row.style.paddingLeft = (depth * 14 + 4) + 'px';
        const open = expanded.has(n.nodeId);
        const tw = el('span', 'tw'); tw.append(glyph('arrow'));
        const line = el('span', 'line');
        if (n.nodeType === 1) {
          const expandable = hasKids(n);
          if (!expandable) tw.classList.add('none');
          if (open && expandable) row.classList.add('open');
          openTag(n, line);
          const name = n.localName || n.nodeName.toLowerCase();
          if (!open && expandable) {
            const only = (n.children || []).length === 1 && n.children[0].nodeType === 3 && n.children[0].nodeValue.length < 80 ? n.children[0].nodeValue.trim() : null;
            if (only !== null) line.append(el('span', 't-text', only)); else line.append(el('span', 'ell', '…'));
            line.append(el('span', 't-dim', '</'), el('span', 't-tag', name), el('span', 't-dim', '>'));
          } else if (!expandable && !VOID.has(name)) line.append(el('span', 't-dim', '</'), el('span', 't-tag', name), el('span', 't-dim', '>'));
        } else if (n.nodeType === 3) { tw.classList.add('none'); const v = n.nodeValue.trim(); line.append(el('span', 't-text', '"' + (v.length > 200 ? v.slice(0, 200) + '…' : v) + '"')); }
        else if (n.nodeType === 8) { tw.classList.add('none'); line.append(el('span', 't-com', '<!--' + n.nodeValue.slice(0, 200) + '-->')); }
        else if (n.nodeType === 10) { tw.classList.add('none'); line.append(el('span', 't-com', '<!DOCTYPE ' + (n.nodeName || 'html') + '>')); }
        else if (n.nodeType === 9) { line.append(el('span', 't-com', '#document')); if (open) row.classList.add('open'); }
        else if (n.nodeType === 11) { line.append(el('span', 't-com', '#shadow-root' + (n.shadowRootType ? ' (' + n.shadowRootType + ')' : ''))); if (open) row.classList.add('open'); }
        else { tw.classList.add('none'); line.append(el('span', 't-dim', n.nodeName)); }
        if (n.nodeId === selected) row.classList.add('sel');
        row.append(tw, line); frag.append(row);
        if (open && (n.nodeType === 1 || n.nodeType === 9 || n.nodeType === 11)) {
          for (const s of n.shadowRoots || []) { if (!expanded.has(s.nodeId)) expanded.add(s.nodeId); }
          if (n.shadowRoots?.length) walk({ children: n.shadowRoots }, depth + 1);
          walk(n, depth + 1);
          if (n.nodeType === 1 && hasKids(n)) {
            const close = el('div', 'row'); close.style.paddingLeft = (depth * 14 + 18) + 'px'; close.dataset.id = n.nodeId;
            close.append(el('span', 't-dim', '</'), el('span', 't-tag', n.localName), el('span', 't-dim', '>'));
            if (n.nodeId === selected) close.classList.add('sel');
            frag.append(close);
          }
        }
      }
    };
    walk(root, 0);
    box.append(frag); box.scrollTop = scroll;
    renderCrumbs();
  }
  function renderCrumbs() {
    const box = $('#crumbs'); box.textContent = '';
    const chain = []; let n = nodes.get(selected);
    while (n && n.nodeType === 1) { chain.unshift(n); n = nodes.get(n.parentId); }
    for (const c of chain) {
      const b = el('button', c.nodeId === selected ? 'on' : '', label(c));
      b.addEventListener('click', () => select(c.nodeId, true));
      box.append(b);
    }
  }
  function label(n) {
    let s = n.localName || n.nodeName.toLowerCase();
    const a = n.attributes || [], at = k => { for (let i = 0; i < a.length; i += 2) if (a[i] === k) return a[i + 1]; return null; };
    const id = at('id'), cls = at('class');
    if (id) s += '#' + id;
    if (cls) s += cls.trim().split(/\s+/).slice(0, 3).map(c => '.' + c).join('');
    return s;
  }
  async function expand(id, on = true) {
    const n = nodes.get(id); if (!n) return;
    if (!on) { expanded.delete(id); scheduleTree(); return; }
    expanded.add(id);
    if (n.nodeType === 1 && n.childNodeCount > 0 && !n.children) await quiet('DOM.requestChildNodes', { nodeId: id, depth: 1 });
    scheduleTree();
  }
  // scrolls only the tree (scrollIntoView would also shift the page itself)
  function scrollRow(row, center) {
    const box = $('#tree'), top = row.offsetTop - box.offsetTop, h = row.offsetHeight;
    if (center) box.scrollTop = top - box.clientHeight / 2 + h / 2;
    else if (top < box.scrollTop) box.scrollTop = top;
    else if (top + h > box.scrollTop + box.clientHeight) box.scrollTop = top + h - box.clientHeight;
  }
  function select(id, reveal) {
    if (!nodes.has(id)) return;
    selected = id;
    if (reveal) { let p = nodes.get(id)?.parentId; while (p) { expanded.add(p); p = nodes.get(p)?.parentId; } }
    renderTree(); renderSide();
    if (reveal) requestAnimationFrame(() => { const r = $(`#tree .row[data-id="${id}"]`); if (r) { scrollRow(r, true); r.classList.add('flash'); } });
  }
  $('#tree').addEventListener('click', e => {
    const row = e.target.closest('.row'); if (!row) return;
    const id = Number(row.dataset.id);
    if (e.target.closest('.tw') || e.target.closest('.ell')) { expand(id, !expanded.has(id)); return; }
    select(id, false);
  });
  $('#tree').addEventListener('dblclick', e => { const row = e.target.closest('.row'); if (row) { const id = Number(row.dataset.id); expand(id, !expanded.has(id)); } });
  let hoverId = 0;
  $('#tree').addEventListener('mousemove', e => {
    const row = e.target.closest('.row'); const id = row ? Number(row.dataset.id) : 0;
    if (id === hoverId) return; hoverId = id;
    const n = nodes.get(id);
    if (n && n.nodeType === 1) quiet('Overlay.highlightNode', { nodeId: id, highlightConfig: HL }); else quiet('Overlay.hideHighlight');
  });
  $('#tree').addEventListener('mouseleave', () => { hoverId = 0; quiet('Overlay.hideHighlight'); });
  $('#tree').addEventListener('keydown', e => {
    const rows = $$('#tree .row').filter((r, i, a) => i === 0 || r.dataset.id !== a[i - 1].dataset.id);
    const ids = [...new Set(rows.map(r => Number(r.dataset.id)))];
    const i = ids.indexOf(selected);
    if (e.key === 'ArrowDown' && i < ids.length - 1) { e.preventDefault(); select(ids[i + 1], false); }
    else if (e.key === 'ArrowUp' && i > 0) { e.preventDefault(); select(ids[i - 1], false); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); expand(selected, true); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); if (expanded.has(selected)) expand(selected, false); else { const p = nodes.get(selected)?.parentId; if (p && nodes.get(p)?.nodeType === 1) select(p, true); } }
    else if (e.key === 'Delete') { e.preventDefault(); removeNode(); }
    else { return; }
    requestAnimationFrame(() => { const r = $('#tree .row.sel'); if (r) scrollRow(r, false); });
  });

  on('DOM.setChildNodes', p => { const parent = nodes.get(p.parentId); if (!parent) return; parent.children = p.nodes; for (const c of p.nodes) index(c, p.parentId); scheduleTree(); });
  on('DOM.childNodeInserted', p => {
    const parent = nodes.get(p.parentNodeId); if (!parent) return;
    parent.childNodeCount = (parent.childNodeCount || 0) + 1;
    if (!parent.children) { scheduleTree(); return; }
    const at = p.previousNodeId ? parent.children.findIndex(c => c.nodeId === p.previousNodeId) + 1 : 0;
    parent.children.splice(at, 0, p.node); index(p.node, parent.nodeId); scheduleTree();
  });
  on('DOM.childNodeRemoved', p => {
    const parent = nodes.get(p.parentNodeId); if (!parent) return;
    if (parent.children) parent.children = parent.children.filter(c => c.nodeId !== p.nodeId);
    parent.childNodeCount = Math.max(0, (parent.childNodeCount || 1) - 1);
    nodes.delete(p.nodeId); if (selected === p.nodeId) { selected = parent.nodeId; renderSide(); }
    scheduleTree();
  });
  on('DOM.childNodeCountUpdated', p => { const n = nodes.get(p.nodeId); if (n) { n.childNodeCount = p.childNodeCount; scheduleTree(); } });
  on('DOM.attributeModified', p => {
    const n = nodes.get(p.nodeId); if (!n) return; const a = n.attributes ||= [];
    let i = 0; for (; i < a.length; i += 2) if (a[i] === p.name) break;
    if (i < a.length) a[i + 1] = p.value; else a.push(p.name, p.value);
    scheduleTree(); if (p.nodeId === selected) sideSoon();
  });
  on('DOM.attributeRemoved', p => { const n = nodes.get(p.nodeId); if (!n?.attributes) return; const a = n.attributes; for (let i = 0; i < a.length; i += 2) if (a[i] === p.name) { a.splice(i, 2); break; } scheduleTree(); });
  on('DOM.characterDataModified', p => { const n = nodes.get(p.nodeId); if (n) { n.nodeValue = p.characterData; scheduleTree(); } });
  let docTimer = 0;
  on('DOM.documentUpdated', () => { clearTimeout(docTimer); docTimer = setTimeout(loadDocument, 120); });

  function pick(onOff) {
    picking = onOff;
    $('#pick').setAttribute('aria-pressed', String(onOff));
    quiet('Overlay.setInspectMode', { mode: onOff ? 'searchForNode' : 'none', highlightConfig: HL });
  }
  $('#pick').addEventListener('click', () => { show('elements'); pick(!picking); });
  on('Overlay.inspectNodeRequested', async p => {
    pick(false);
    const r = await quiet('DOM.pushNodesByBackendIdsToFrontend', { backendNodeIds: [p.backendNodeId] });
    const id = r?.nodeIds?.[0];
    if (id) { show('elements'); setTimeout(() => select(id, true), 30); }
  });
  on('Overlay.inspectModeCanceled', () => { picking = false; $('#pick').setAttribute('aria-pressed', 'false'); });
  addEventListener('keydown', e => {
    if (e.ctrlKey && e.shiftKey && e.code === 'KeyC') { e.preventDefault(); show('elements'); pick(!picking); }
    if (e.key === 'Escape' && picking) pick(false);
    if (e.key === 'F12') { e.preventDefault(); api.action('devtools'); }
  });

  /* side panel */
  for (const b of $$('.side-tabs [data-side]')) b.addEventListener('click', () => { sideTab = b.dataset.side; for (const x of $$('.side-tabs [data-side]')) x.setAttribute('aria-pressed', String(x === b)); renderSide(); });
  let sideTimer = 0; const sideSoon = () => { clearTimeout(sideTimer); sideTimer = setTimeout(renderSide, 150); };
  let sideGen = 0, editing = false;
  async function renderSide() {
    if (editing) return;
    const body = $('#side-body'), my = ++sideGen;
    const n = nodes.get(selected);
    $('#node-actions').hidden = !(n && n.nodeType === 1);
    if (!n || n.nodeType !== 1) { body.replaceChildren(el('p', 'muted', t('Wybierz element w drzewie albo na stronie.'))); return; }
    if (sideTab === 'styles') {
      const r = await quiet('CSS.getMatchedStylesForNode', { nodeId: selected });
      if (my !== sideGen) return;
      const out = document.createDocumentFragment();
      // element.style (editable)
      const inline = el('div', 'rule'); inline.append(el('span', 'sel-t', 'element.style'), ' {');
      const area = el('textarea'); area.spellcheck = false; area.setAttribute('translate', 'no');
      const attrs = n.attributes || []; let style = ''; for (let i = 0; i < attrs.length; i += 2) if (attrs[i] === 'style') style = attrs[i + 1];
      area.value = style.split(';').map(s => s.trim()).filter(Boolean).join(';\n') + (style.trim() ? ';' : '');
      area.placeholder = 'color: red;';
      area.addEventListener('focus', () => { editing = true; });
      area.addEventListener('blur', async () => { editing = false; const v = area.value.replace(/\n/g, ' ').trim(); if (v !== style.trim()) await quiet(v ? 'DOM.setAttributeValue' : 'DOM.removeAttribute', v ? { nodeId: n.nodeId, name: 'style', value: v } : { nodeId: n.nodeId, name: 'style' }); });
      area.addEventListener('keydown', e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) area.blur(); });
      inline.append(area, '}'); out.append(inline);
      const rules = (r?.matchedCSSRules || []).slice().reverse();
      for (const m of rules) {
        const rule = m.rule; if (!rule?.style) continue;
        const box = el('div', 'rule');
        const src = rule.origin === 'user-agent' ? t('arkusz przeglądarki') : (rule.styleSheetId ? sheetName(rule) : '');
        if (src) box.append(el('span', 'src', src));
        box.append(el('span', 'sel-t', rule.selectorList?.text || ''), ' {');
        for (const p of rule.style.cssProperties || []) {
          if (!p.value && !p.text) continue;
          if (p.implicit || (!p.range && rule.origin !== 'user-agent' && !p.text)) continue;
          const d = el('div', 'decl' + (p.disabled ? ' off' : ''));
          d.append(el('span', 'p', p.name), ': ', el('span', 'v', p.value + (p.important ? ' !important' : '')), ';');
          box.append(d);
        }
        box.append(el('div', '', '}'));
        if (rule.media?.length) box.prepend(el('div', 't-dim', '@media ' + rule.media.map(x => x.text).join(', ')));
        out.append(box);
      }
      body.replaceChildren(out);
    } else if (sideTab === 'computed') {
      const r = await quiet('CSS.getComputedStyleForNode', { nodeId: selected });
      if (my !== sideGen) return;
      const wrap = el('div', 'computed'); const input = el('input'); input.type = 'search'; input.placeholder = t('Filtruj właściwości');
      const list = el('div');
      const props = (r?.computedStyle || []).filter(p => !p.name.startsWith('-webkit-')).sort((a, b) => a.name.localeCompare(b.name));
      const draw = () => { list.replaceChildren(...props.filter(p => p.name.includes(input.value.trim().toLowerCase())).map(p => { const d = el('div'); d.append(el('span', 'p', p.name), el('span', 'v', p.value)); return d; })); };
      input.addEventListener('input', draw); draw(); wrap.append(input, list); body.replaceChildren(wrap);
    } else {
      const r = await quiet('DOM.getBoxModel', { nodeId: selected });
      if (my !== sideGen) return;
      const m = r?.model;
      if (!m) { body.replaceChildren(el('p', 'muted', t('Ten element nie jest wyświetlany.'))); return; }
      const side = (a, b) => [Math.round(b[1] - a[1]), Math.round(a[2] - b[2]), Math.round(a[5] - b[5]), Math.round(b[0] - a[0])];
      const [mt, mr, mb, ml] = side(m.margin, m.border), [bt, br, bb, bl] = side(m.border, m.padding), [pt, pr, pb, pl] = side(m.padding, m.content);
      const layer = (cls, name, v, inner) => { const d = el('div', 'layer ' + cls); d.append(el('small', '', name), el('span', 'n', String(v[0])), (() => { const row = el('div'); row.style.cssText = 'display:flex;align-items:center;gap:10px'; row.append(el('span', '', String(v[3])), inner, el('span', '', String(v[1]))); return row; })(), el('span', 'n', String(v[2]))); return d; };
      const content = el('div', 'layer c', Math.round(m.width - pl - pr - bl - br) + ' × ' + Math.round(m.height - pt - pb - bt - bb));
      const box = el('div', 'box');
      box.append(layer('m', 'margin', [mt, mr, mb, ml], layer('b', 'border', [bt, br, bb, bl], layer('pd', 'padding', [pt, pr, pb, pl], content))));
      body.replaceChildren(box, el('p', 'muted', `${Math.round(m.width)} × ${Math.round(m.height)} px`));
    }
  }
  const sheets = new Map();
  function sheetName(rule) {
    const h = sheets.get(rule.styleSheetId);
    return h || (rule.origin === 'inspector' ? 'inspector' : t('arkusz strony'));
  }
  on('CSS.styleSheetAdded', p => { const u = p.header?.sourceURL || ''; sheets.set(p.header.styleSheetId, u ? u.split(/[?#]/)[0].split('/').pop() || u : (p.header.isInline ? '<style>' : '')); });
  EVENTS.push('CSS.styleSheetAdded');

  $('#edit-html').addEventListener('click', async () => {
    const id = selected; const r = await quiet('DOM.getOuterHTML', { nodeId: id }); if (!r) return;
    editing = true;
    const box = el('div', 'editor'); const area = el('textarea'); area.value = r.outerHTML; area.spellcheck = false; area.setAttribute('translate', 'no');
    const btns = el('div', 'btns'); const cancel = el('button', 'btn', t('Anuluj')), save = el('button', 'btn primary', t('Zapisz'));
    cancel.onclick = () => { editing = false; renderSide(); };
    save.onclick = async () => { editing = false; await quiet('DOM.setOuterHTML', { nodeId: id, outerHTML: area.value }); renderSide(); };
    area.addEventListener('keydown', e => { if (e.key === 'Enter' && e.ctrlKey) save.click(); if (e.key === 'Escape') cancel.click(); });
    btns.append(cancel, save); box.append(area, btns); $('#side-body').replaceChildren(box); area.focus();
  });
  $('#copy-selector').addEventListener('click', () => {
    const parts = []; let n = nodes.get(selected);
    while (n && n.nodeType === 1) {
      const a = n.attributes || []; let id = null; for (let i = 0; i < a.length; i += 2) if (a[i] === 'id') id = a[i + 1];
      if (id && /^[A-Za-z][\w-]*$/.test(id)) { parts.unshift('#' + id); break; }
      const parent = nodes.get(n.parentId); let s = n.localName;
      const same = (parent?.children || []).filter(c => c.localName === n.localName);
      if (same.length > 1) s += `:nth-of-type(${same.indexOf(n) + 1})`;
      parts.unshift(s); n = parent;
    }
    navigator.clipboard?.writeText(parts.join(' > ')).catch(() => {});
    const b = $('#copy-selector'); b.lastChild.textContent = t('Skopiowano'); setTimeout(() => { b.lastChild.textContent = t('Kopiuj selektor'); }, 1200);
  });
  async function removeNode() { const n = nodes.get(selected); if (!n || n.nodeType !== 1 || ['html', 'head', 'body'].includes(n.localName)) return; await quiet('DOM.removeNode', { nodeId: n.nodeId }); }
  $('#remove-node').addEventListener('click', removeNode);

  /* ---------- console ---------- */
  const entries = []; let level = 'all', filter = '', errors = 0, warnings = 0, sticky = true;
  const out = $('#console-out');
  function resetConsole() { entries.length = 0; errors = 0; warnings = 0; out.textContent = ''; badges(); }
  function badges() { const e = $('#badge-err'), w = $('#badge-warn'); e.hidden = !errors; e.textContent = errors > 99 ? '99+' : errors; w.hidden = !warnings; w.textContent = warnings > 99 ? '99+' : warnings; }
  const levelOf = type => ({ error: 'error', assert: 'error', warning: 'warning', warn: 'warning', info: 'info', debug: 'log', verbose: 'log' })[type] || 'log';
  function visible(entry) { if (entry.kind === 'nav' || entry.kind === 'input' || entry.kind === 'result') return level === 'all' || (entry.kind === 'result' && entry.level === level); if (level !== 'all' && entry.level !== level) return false; return !filter || entry.text.toLowerCase().includes(filter); }
  function scrollConsole(force) { if (force || sticky) out.scrollTop = out.scrollHeight; }
  out.addEventListener('scroll', () => { sticky = out.scrollTop + out.clientHeight >= out.scrollHeight - 30; });
  function add(entry) {
    const last = entries[entries.length - 1];
    if (last && entry.kind === 'log' && last.kind === 'log' && last.text === entry.text && last.level === entry.level && last.where === entry.where && !entry.objects) {
      last.count = (last.count || 1) + 1; if (last.node) { let c = last.node.querySelector('.count'); if (!c) { c = el('span', 'count'); last.node.querySelector('.body').prepend(c); } c.textContent = last.count; }
      return;
    }
    entries.push(entry);
    if (entries.length > 3000) { const old = entries.shift(); old.node?.remove(); }
    if (entry.level === 'error' && entry.kind !== 'result') errors++; if (entry.level === 'warning') warnings++; badges();
    entry.node = draw(entry); entry.node.hidden = !visible(entry); out.append(entry.node); scrollConsole();
  }
  function draw(entry) {
    const row = el('div', 'msg ' + (entry.kind === 'log' ? entry.level : entry.kind) + (entry.kind === 'result' && entry.level === 'error' ? ' error' : ''));
    const lv = el('span', 'lv', entry.kind === 'input' ? '›' : entry.kind === 'result' ? '‹' : entry.level === 'error' ? '✕' : entry.level === 'warning' ? '⚠' : entry.level === 'info' ? 'ℹ' : '');
    const body = el('div', 'body');
    if (entry.args) entry.args.forEach((a, i) => { if (i) body.append(' '); body.append(value(a, i === 0 && entry.kind === 'log')); });
    else body.textContent = entry.text;
    if (entry.stack) body.append(el('div', 't-dim', entry.stack));
    row.append(lv, body);
    if (entry.where) row.append(el('span', 'where', entry.where));
    return row;
  }
  function plain(a) {
    if (!a) return '';
    if (a.type === 'string') return a.value;
    if ('value' in a && a.type !== 'object') return String(a.value);
    if (a.unserializableValue) return a.unserializableValue;
    return a.description || a.className || a.type;
  }
  function value(a, top) {
    if (!a) return el('span', '', '');
    switch (a.type) {
      case 'string': return el('span', top ? '' : 'o-str', top ? a.value : JSON.stringify(a.value));
      case 'number': case 'bigint': return el('span', 'o-num', a.unserializableValue || String(a.value));
      case 'boolean': return el('span', 'o-bool', String(a.value));
      case 'undefined': return el('span', 'o-null', 'undefined');
      case 'symbol': return el('span', 'o-str', a.description);
      case 'function': return el('span', 'o-fn', 'ƒ ' + (a.description || '').split('\n')[0].slice(0, 120));
      case 'object': {
        if (a.subtype === 'null') return el('span', 'o-null', 'null');
        const box = el('span', 'obj'); const head = el('span', 'head');
        head.append(preview(a)); box.append(head);
        if (a.objectId) head.addEventListener('click', async e => {
          e.stopPropagation();
          if (box.classList.toggle('open')) {
            const r = await quiet('Runtime.getProperties', { objectId: a.objectId, ownProperties: true, generatePreview: true });
            const kidsBox = el('div', 'kids');
            for (const p of (r?.result || []).slice(0, 400)) {
              if (!p.value && !p.get) continue;
              const line = el('div'); line.append(el('span', 'o-key', p.name), ': ', p.value ? value(p.value) : el('span', 'o-fn', '(…)')); kidsBox.append(line);
            }
            if (r?.internalProperties) for (const p of r.internalProperties.slice(0, 20)) { if (!p.value) continue; const line = el('div'); line.append(el('span', 'o-key t-dim', p.name), ': ', value(p.value)); kidsBox.append(line); }
            box.querySelector('.kids')?.remove(); box.append(kidsBox);
          } else box.querySelector('.kids')?.remove();
        });
        return box;
      }
      default: return el('span', '', plain(a));
    }
  }
  function preview(a) {
    const p = a.preview; const span = el('span');
    if (!p || a.subtype === 'node' || a.subtype === 'error' || a.subtype === 'regexp' || a.subtype === 'date') { span.textContent = a.description || a.className || 'Object'; if (a.subtype === 'error') span.className = 'o-str'; return span; }
    const arr = p.subtype === 'array' || p.subtype === 'typedarray';
    span.append((arr ? (a.description || '').replace(/\(\d+\)$/, m => m) + ' ' : (a.className && a.className !== 'Object' ? a.className + ' ' : '')) + (arr ? '[' : '{'));
    (p.properties || []).forEach((q, i) => {
      if (i) span.append(', ');
      if (!arr) span.append(el('span', 'o-key', q.name), ': ');
      const cls = q.type === 'string' ? 'o-str' : q.type === 'number' ? 'o-num' : q.type === 'boolean' || q.value === 'null' ? 'o-bool' : '';
      span.append(el('span', cls, q.type === 'string' ? JSON.stringify(q.value) : q.value ?? q.type));
    });
    if (p.entries) span.append(' …');
    if (p.overflow) span.append(', …');
    span.append(arr ? ']' : '}');
    return span;
  }
  const where = (u, line) => { if (!u) return ''; const name = u.split(/[?#]/)[0].split('/').pop() || u; return line != null ? `${name}:${line + 1}` : name; };
  on('Runtime.consoleAPICalled', p => {
    if (p.type === 'clear') { resetConsole(); add({ kind: 'nav', text: t('Konsola została wyczyszczona') }); return; }
    if (['startGroup', 'startGroupCollapsed', 'endGroup'].includes(p.type) && !(p.args || []).length) return;
    const args = p.args || [];
    // %c / %s formatting: drop format specifiers for a clean line
    if (args[0]?.type === 'string' && /%[sdifoOc]/.test(args[0].value)) {
      let i = 1; const text = args[0].value.replace(/%([sdifoOc])/g, (m, k) => { const a = args[i++]; if (k === 'c') return ''; return a ? plain(a) : m; });
      args.splice(0, i, { type: 'string', value: text });
    }
    const frame = p.stackTrace?.callFrames?.[0];
    const lv = p.type === 'assert' ? 'error' : levelOf(p.type);
    add({ kind: 'log', level: lv, args, objects: args.some(a => a.objectId), text: args.map(plain).join(' '), where: where(frame?.url, frame?.lineNumber) });
  });
  on('Runtime.exceptionThrown', p => {
    const d = p.exceptionDetails || {}; const ex = d.exception;
    const text = ex?.description || d.text || 'Error';
    add({ kind: 'log', level: 'error', text: (d.text && d.text !== 'Uncaught' && !text.startsWith(d.text) ? d.text + ' ' : 'Uncaught ') + text, where: where(d.url, d.lineNumber) });
  });
  on('Log.entryAdded', p => { const e = p.entry || {}; add({ kind: 'log', level: levelOf(e.level), text: e.text || '', where: where(e.url, e.lineNumber) }); });
  on('Page.frameNavigated', p => {
    if (p.frame?.parentId) return;
    url = p.frame?.url || url;
    if (!$('#console-preserve').checked) resetConsole();
    add({ kind: 'nav', text: t('Przejście do') + ' ' + url });
    mainFrame = p.frame?.id || mainFrame;
    if (current === 'application') loadStore();
  });
  // filters
  for (const b of $$('#console-levels button')) b.addEventListener('click', () => { level = b.dataset.level; for (const x of $$('#console-levels button')) x.setAttribute('aria-pressed', String(x === b)); refilter(); });
  $('#console-filter').addEventListener('input', e => { filter = e.target.value.trim().toLowerCase(); refilter(); });
  function refilter() { for (const e of entries) if (e.node) e.node.hidden = !visible(e); scrollConsole(true); }
  $('#console-clear').addEventListener('click', () => { resetConsole(); quiet('Runtime.discardConsoleEntries'); quiet('Log.clear'); });
  // prompt
  const input = $('#console-in'); const history = []; let hIndex = 0, draft = '';
  try { history.push(...JSON.parse(localStorage.getItem('orbit-console-history') || '[]').slice(-100)); } catch {}
  hIndex = history.length;
  const grow = () => { input.style.height = 'auto'; input.style.height = Math.min(160, input.scrollHeight) + 'px'; };
  input.addEventListener('input', grow);
  input.addEventListener('keydown', async e => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault(); const code = input.value; if (!code.trim()) return;
      if (history[history.length - 1] !== code) history.push(code); if (history.length > 100) history.shift(); hIndex = history.length;
      try { localStorage.setItem('orbit-console-history', JSON.stringify(history)); } catch {}
      input.value = ''; grow();
      add({ kind: 'input', text: code });
      const r = await send('Runtime.evaluate', { expression: code, includeCommandLineAPI: true, replMode: true, generatePreview: true, userGesture: true, awaitPromise: true, objectGroup: 'console' }).catch(err => ({ error: err }));
      if (r.error) { add({ kind: 'result', level: 'error', text: String(r.error.message || r.error) }); return; }
      if (r.exceptionDetails) add({ kind: 'result', level: 'error', text: 'Uncaught ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text) });
      else add({ kind: 'result', level: 'log', args: [r.result], text: plain(r.result) });
      sticky = true; scrollConsole(true);
    } else if (e.key === 'ArrowUp' && !input.value.slice(0, input.selectionStart).includes('\n') && hIndex > 0) {
      e.preventDefault(); if (hIndex === history.length) draft = input.value; input.value = history[--hIndex]; grow();
    } else if (e.key === 'ArrowDown' && !input.value.slice(input.selectionEnd).includes('\n') && hIndex < history.length) {
      e.preventDefault(); hIndex++; input.value = hIndex === history.length ? draft : history[hIndex]; grow();
    } else if (e.key === 'l' && e.ctrlKey) { e.preventDefault(); $('#console-clear').click(); }
  });
  out.addEventListener('click', e => { if (!e.target.closest('.obj') && !getSelection().toString()) input.focus(); });

  /* ---------- network ---------- */
  let mainFrame = '';
  const reqs = new Map(); let order = [], netType = 'all', netFilter = '', netSel = null, netTab = 'headers', firstTs = 0, loadTs = 0, netQueued = false;
  function resetNetwork() { reqs.clear(); order = []; netSel = null; firstTs = 0; loadTs = 0; $('#net-detail').hidden = true; renderNet(); }
  const typeOf = r => { const ty = (r.type || '').toLowerCase(); if (ty === 'xhr' || ty === 'fetch' || ty === 'eventsource' || ty === 'websocket') return 'xhr'; if (ty === 'document') return 'doc'; if (ty === 'script') return 'js'; if (ty === 'stylesheet') return 'css'; if (ty === 'image') return 'img'; if (ty === 'media') return 'media'; if (ty === 'font') return 'font'; return 'other'; };
  const shortName = u => { try { const x = new URL(u); if (x.protocol === 'data:') return u.slice(0, 40); return (x.pathname.split('/').filter(Boolean).pop() || x.host) + (x.search.length > 1 ? x.search.slice(0, 40) : ''); } catch { return u.slice(0, 60); } };
  on('Network.requestWillBeSent', p => {
    if (p.type === 'Document' && p.requestId === p.loaderId && (!mainFrame || p.frameId === mainFrame) && !p.redirectResponse && !$('#net-preserve').checked) resetNetwork();
    if (!firstTs) firstTs = p.timestamp;
    const old = reqs.get(p.requestId);
    if (old && p.redirectResponse) { old.status = p.redirectResponse.status; old.end = p.timestamp; const id = p.requestId + ':' + order.length; reqs.set(id, old); order[order.indexOf(p.requestId)] = id; }
    reqs.set(p.requestId, { id: p.requestId, url: p.request.url, method: p.request.method, type: p.type, start: p.timestamp, reqHeaders: p.request.headers, post: p.request.postData, initiator: p.initiator?.type });
    order.push(p.requestId); if (order.length > 3000) reqs.delete(order.shift());
    netSoon();
  });
  on('Network.responseReceived', p => { const r = reqs.get(p.requestId); if (!r) return; Object.assign(r, { status: p.response.status, statusText: p.response.statusText, mime: p.response.mimeType, resHeaders: p.response.headers, remote: p.response.remoteIPAddress, protocol: p.response.protocol, cached: p.response.fromDiskCache || p.response.fromServiceWorker, type: p.type || r.type }); netSoon(); });
  on('Network.dataReceived', p => { const r = reqs.get(p.requestId); if (r) r.decoded = (r.decoded || 0) + (p.dataLength || 0); });
  on('Network.loadingFinished', p => { const r = reqs.get(p.requestId); if (!r) return; r.end = p.timestamp; r.size = p.encodedDataLength; netSoon(); });
  on('Network.loadingFailed', p => { const r = reqs.get(p.requestId); if (!r) return; r.end = p.timestamp; r.failed = p.canceled ? t('anulowano') : p.blockedReason ? t('zablokowano') : p.errorText; netSoon(); });
  on('Page.loadEventFired', p => { loadTs = p.timestamp; netSoon(); });
  function netSoon() { if (netQueued || current !== 'network') return; netQueued = true; setTimeout(() => { netQueued = false; renderNet(); }, 120); }
  function netVisible(r) { if (netType !== 'all' && typeOf(r) !== netType) return false; return !netFilter || r.url.toLowerCase().includes(netFilter); }
  function renderNet() {
    const box = $('#net-rows'); if (!box || current !== 'network') return;
    const stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 20;
    const frag = document.createDocumentFragment(); let n = 0, bytes = 0, shown = 0;
    for (const id of order) {
      const r = reqs.get(id); if (!r) continue; n++; bytes += r.size || 0;
      if (!netVisible(r)) continue; shown++;
      const row = el('div', 'net-row' + (r.failed || r.status >= 400 ? ' fail' : '') + (netSel === id ? ' sel' : '')); row.dataset.id = id; row.title = r.url;
      const nm = el('span', 'nm'); const dot = el('i', typeOf(r)); nm.append(dot, el('span', '', shortName(r.url)));
      row.append(nm, el('span', '', r.failed ? '✕' : r.status ? String(r.status) : '…'), el('span', '', (r.type || '').toLowerCase()), el('span', '', r.cached ? t('pamięć') : r.failed ? r.failed : fmtBytes(r.size)), el('span', '', r.end ? fmtMs((r.end - r.start) * 1000) : '…'));
      frag.append(row);
    }
    box.replaceChildren(frag); if (stick) box.scrollTop = box.scrollHeight;
    const st = $('#net-status'); st.textContent = '';
    st.append(el('span', '', `${shown} / ${n} ${t('żądań')}`), el('span', '', `${fmtBytes(bytes)} ${t('przesłano')}`));
    if (loadTs > firstTs && firstTs) st.append(el('span', '', `${t('Wczytano w')} ${fmtMs((loadTs - firstTs) * 1000)}`));
  }
  $('#net-rows').addEventListener('click', e => { const row = e.target.closest('.net-row'); if (!row) return; netSel = row.dataset.id; renderNet(); detail(); });
  for (const b of $$('#net-types button')) b.addEventListener('click', () => { netType = b.dataset.type; for (const x of $$('#net-types button')) x.setAttribute('aria-pressed', String(x === b)); renderNet(); });
  $('#net-filter').addEventListener('input', e => { netFilter = e.target.value.trim().toLowerCase(); renderNet(); });
  $('#net-clear').addEventListener('click', resetNetwork);
  $('#net-reload').addEventListener('click', () => { quiet('Page.reload', { ignoreCache: $('#net-cache').checked }); });
  $('#net-cache').addEventListener('change', e => quiet('Network.setCacheDisabled', { cacheDisabled: e.target.checked }));
  $('#net-detail-close').addEventListener('click', () => { netSel = null; $('#net-detail').hidden = true; renderNet(); });
  for (const b of $$('[data-net]')) b.addEventListener('click', () => { netTab = b.dataset.net; for (const x of $$('[data-net]')) x.setAttribute('aria-pressed', String(x === b)); detail(); });
  async function detail() {
    const r = reqs.get(netSel); const pane = $('#net-detail'), body = $('#net-detail-body');
    if (!r) { pane.hidden = true; return; }
    pane.hidden = false;
    if (netTab === 'headers') {
      const hd = el('div', 'hd'); const sect = (title, obj) => { hd.append(el('h4', '', title)); for (const [k, v] of Object.entries(obj || {})) { const d = el('div'); d.append(el('span', 'k', k + ':'), el('span', 'v', String(v))); hd.append(d); } };
      sect(t('Ogólne'), { URL: r.url, [t('Metoda')]: r.method, Status: r.failed ? r.failed : `${r.status || '…'} ${r.statusText || ''}`, [t('Adres zdalny')]: r.remote || '–', [t('Protokół')]: r.protocol || '–', [t('Czas')]: r.end ? fmtMs((r.end - r.start) * 1000) : '…' });
      if (r.resHeaders) sect(t('Nagłówki odpowiedzi'), r.resHeaders);
      sect(t('Nagłówki żądania'), r.reqHeaders);
      if (r.post) { hd.append(el('h4', '', t('Treść żądania'))); hd.append(el('pre', 'resp', r.post.slice(0, 20000))); }
      body.replaceChildren(hd);
    } else {
      body.replaceChildren(el('p', 'muted', t('Wczytywanie…')));
      const res = await quiet('Network.getResponseBody', { requestId: r.id.split(':')[0] });
      if (netSel !== r.id) return;
      if (!res) { body.replaceChildren(el('p', 'muted', t('Brak treści odpowiedzi dla tego żądania.'))); return; }
      if (res.base64Encoded && (r.mime || '').startsWith('image/')) { const img = el('img', 'resp-img'); img.src = `data:${r.mime};base64,${res.body}`; body.replaceChildren(img); return; }
      let text = res.base64Encoded ? t('(dane binarne)') : res.body;
      if (/json/.test(r.mime || '')) { try { text = JSON.stringify(JSON.parse(text), null, 2); } catch {} }
      body.replaceChildren(el('pre', 'resp', text.length > 300000 ? text.slice(0, 300000) + '\n…' : text));
    }
  }

  /* ---------- application ---------- */
  let store = 'local', storeFilter = '';
  const origin = () => { try { return new URL(url).origin; } catch { return ''; } };
  for (const b of $$('#app-nav button')) b.addEventListener('click', () => { store = b.dataset.store; for (const x of $$('#app-nav button')) x.setAttribute('aria-pressed', String(x === b)); loadStore(); });
  $('#app-refresh').addEventListener('click', loadStore);
  $('#app-filter').addEventListener('input', e => { storeFilter = e.target.value.trim().toLowerCase(); loadStore(); });
  function table(head, rows, del) {
    const tb = el('table'); const tr = el('tr'); for (const h of [...head, '']) tr.append(el('th', '', h)); tb.append(tr);
    for (const r of rows) {
      if (storeFilter && !r.join(' ').toLowerCase().includes(storeFilter)) continue;
      const row = el('tr'); for (const c of r) { const td = el('td', '', c); td.title = c; row.append(td); }
      const act = el('td', 'act'); const b = el('button'); b.title = t('Usuń'); b.setAttribute('aria-label', t('Usuń')); b.append(glyph('trash')); b.onclick = async () => { await del(r); loadStore(); }; act.append(b); row.append(act); tb.append(row);
    }
    return tb;
  }
  async function loadStore() {
    const box = $('#app-table'); const o = origin();
    $('#app-title').textContent = o;
    if (!o || tab == null) { box.replaceChildren(el('p', 'muted', t('Otwórz stronę internetową, aby ją zbadać.'))); return; }
    if (store === 'local' || store === 'session') {
      const storageId = { securityOrigin: o, isLocalStorage: store === 'local' };
      const r = await quiet('DOMStorage.getDOMStorageItems', { storageId });
      const items = r?.entries || [];
      box.replaceChildren(items.length ? table([t('Klucz'), t('Wartość')], items, ([key]) => quiet('DOMStorage.removeDOMStorageItem', { storageId, key })) : el('p', 'muted', t('Brak zapisanych danych.')));
    } else if (store === 'cookies') {
      const r = await quiet('Network.getCookies', { urls: [url] });
      const cookies = r?.cookies || [];
      box.replaceChildren(cookies.length ? table([t('Nazwa'), t('Wartość'), t('Domena'), t('Ścieżka'), t('Wygasa')], cookies.map(c => [c.name, c.value, c.domain, c.path, c.session ? t('Sesja') : new Date(c.expires * 1000).toLocaleString()]), ([name, , domain, path]) => quiet('Network.deleteCookies', { name, domain, path })) : el('p', 'muted', t('Brak plików cookie dla tej strony.')));
    } else {
      const wrap = el('div', 'clear'); wrap.append(el('p', '', t('Usuń pliki cookie, pamięć lokalną, bazy danych i pamięć podręczną tej witryny.')));
      const b = el('button', 'btn danger', t('Wyczyść dane witryny'));
      b.onclick = async () => { b.disabled = true; await quiet('Storage.clearDataForOrigin', { origin: o, storageTypes: 'all' }); await quiet('Network.deleteCookies', { name: '', url }); const r = await quiet('Network.getCookies', { urls: [url] }); for (const c of r?.cookies || []) await quiet('Network.deleteCookies', { name: c.name, domain: c.domain, path: c.path }); b.textContent = t('Wyczyszczono'); };
      wrap.append(b); box.replaceChildren(wrap);
    }
  }

  /* ---------- performance ---------- */
  let perfTimer = 0; const heap = [];
  const METRICS = [['JSHeapUsedSize', 'Pamięć JS w użyciu', fmtBytes], ['JSHeapTotalSize', 'Pamięć JS przydzielona', fmtBytes], ['Nodes', 'Węzły DOM', String], ['JSEventListeners', 'Detektory zdarzeń', String], ['Documents', 'Dokumenty', String], ['Frames', 'Ramki', String], ['LayoutCount', 'Przeliczenia układu', String], ['RecalcStyleCount', 'Przeliczenia stylów', String], ['ScriptDuration', 'Czas skryptów', v => fmtMs(v * 1000)], ['TaskDuration', 'Czas zadań', v => fmtMs(v * 1000)]];
  async function startPerf() {
    stopPerf(); await quiet('Performance.enable');
    const tickPerf = async () => {
      const r = await quiet('Performance.getMetrics'); if (!r) return;
      const m = Object.fromEntries((r.metrics || []).map(x => [x.name, x.value]));
      const cards = $('#perf-cards'); cards.textContent = '';
      for (const [k, name, f] of METRICS) { if (!(k in m)) continue; const c = el('div', 'card'); c.append(el('small', '', t(name)), el('b', '', f(Math.round(m[k] * 1000) / 1000))); cards.append(c); }
      heap.push(m.JSHeapUsedSize || 0); if (heap.length > 60) heap.shift();
      $('#perf-heap').textContent = fmtBytes(m.JSHeapUsedSize);
      chart();
    };
    tickPerf(); perfTimer = setInterval(tickPerf, 1000);
  }
  function stopPerf() { clearInterval(perfTimer); perfTimer = 0; }
  function chart() {
    const c = $('#perf-chart'), w = c.clientWidth, h = 90, dpr = devicePixelRatio || 1; c.width = w * dpr; c.height = h * dpr;
    const g = c.getContext('2d'); g.scale(dpr, dpr); if (heap.length < 2) return;
    const max = Math.max(...heap) * 1.15 || 1, step = w / 59;
    const accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#5b6ee1';
    g.beginPath(); heap.forEach((v, i) => { const x = w - (heap.length - 1 - i) * step, y = h - (v / max) * (h - 6); i ? g.lineTo(x, y) : g.moveTo(x, y); });
    g.strokeStyle = accent; g.lineWidth = 2; g.lineJoin = 'round'; g.stroke();
    g.lineTo(w, h); g.lineTo(w - (heap.length - 1) * step, h); g.closePath(); g.globalAlpha = .14; g.fillStyle = accent; g.fill();
  }
  const emu = async () => {
    const dev = $('#emu-device').value;
    if (dev) { const [w, h, s, mob] = dev.split('x').map(Number); await quiet('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: s, mobile: !!mob }); await quiet('Emulation.setTouchEmulationEnabled', { enabled: !!mob, maxTouchPoints: mob ? 5 : 1 }); }
    else { await quiet('Emulation.clearDeviceMetricsOverride'); await quiet('Emulation.setTouchEmulationEnabled', { enabled: false }); }
    const features = []; const sc = $('#emu-scheme').value, mo = $('#emu-motion').value;
    if (sc) features.push({ name: 'prefers-color-scheme', value: sc }); if (mo) features.push({ name: 'prefers-reduced-motion', value: mo });
    await quiet('Emulation.setEmulatedMedia', { media: $('#emu-media').value, features });
  };
  for (const s of ['#emu-device', '#emu-scheme', '#emu-motion', '#emu-media']) $(s).addEventListener('change', emu);

  /* ---------- state: language & theme ---------- */
  function paint(s) {
    if (!s) return;
    const d = document.documentElement;
    if (typeof s.dark === 'boolean') d.dataset.theme = s.dark ? 'dark' : 'light';
    if (s.preferences?.accent) d.dataset.accent = s.preferences.accent;
  }
  api.onState(paint);
  api.action('state').then(s => { paint(s); window.__orbitEvent?.('state', s); }).catch(() => {});
  $('#empty').hidden = false;
  api.action('inspector23-ready').catch(() => {});
})();
