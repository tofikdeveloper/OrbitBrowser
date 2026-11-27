// Orbit 0.24 — tabs follow the pointer and the others slide out of the way.
// Drop on a tab group to add it there, or pull it down onto the page to open
// it in split view.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const list = $('#tabs');
  if (!list) return;
  const motion = () => document.documentElement.dataset.motion !== 'off' && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  let drag = null, swallowClick = 0;

  // the old HTML drag (it could only swap two tabs) is replaced
  document.addEventListener('dragstart', e => { if (e.target.closest?.('#tabs>.tab')) e.preventDefault(); }, true);
  const groups = window.renderTabGroups;
  if (typeof groups === 'function') window.renderTabGroups = s => { const r = groups(s); for (const t of list.querySelectorAll(':scope>.tab')) t.draggable = false; return r; };
  for (const t of list.querySelectorAll(':scope>.tab')) t.draggable = false;

  const vertical = () => document.body.classList.contains('tabs-vertical');
  const shown = el => el.offsetParent !== null && el.getBoundingClientRect().width > 0;

  list.addEventListener('pointerdown', e => {
    const tab = e.target.closest('#tabs>.tab');
    if (!tab || e.button !== 0 || e.target.closest('button') || drag) return;
    drag = { tab, id: Number(tab.dataset.id), x: e.clientX, y: e.clientY, pointer: e.pointerId, started: false };
  });

  function start(e) {
    const { tab } = drag;
    const tabs = [...list.querySelectorAll(':scope>.tab')].filter(shown);
    const from = tabs.indexOf(tab);
    if (from < 0) { drag = null; return; }
    const v = vertical();
    Object.assign(drag, {
      started: true, v, from, to: from,
      others: tabs.filter(t => t !== tab).map(el => ({ el, r: el.getBoundingClientRect(), pinned: el.classList.contains('pinned') })),
      rect: tab.getBoundingClientRect(), pinned: tab.classList.contains('pinned'),
      strip: list.getBoundingClientRect(), split: false, over: null
    });
    try { tab.setPointerCapture(drag.pointer); } catch {}
    act('tab-preview-hide');
    tab.classList.add('tab25-lifted');
    document.body.classList.add('tab25-drag');
    for (const o of drag.others) o.el.classList.add('tab25-slide');
    move(e);
  }

  function size() {
    const { rect, others, v } = drag;
    // gap between neighbouring tabs, measured so custom looks keep their spacing
    const a = others[0]?.r, b = others[1]?.r;
    const gap = a && b ? Math.max(0, v ? b.top - a.bottom : b.left - a.right) : 5;
    return (v ? rect.height : rect.width) + gap;
  }

  function move(e) {
    const d = drag;
    const dx = e.clientX - d.x, dy = e.clientY - d.y;
    // pulled away from the strip: offer split view
    const away = d.v ? e.clientX > d.strip.right + 70 : e.clientY > d.strip.bottom + 70;
    const back = d.v ? e.clientX < d.strip.right + 30 : e.clientY < d.strip.bottom + 30;
    if (!d.split && away) splitMode(true);
    else if (d.split && back) splitMode(false);
    if (d.split) {
      d.tab.style.transform = `translate(${dx}px,${dy}px) scale(.92)`;
      const side = document.elementFromPoint(e.clientX, e.clientY)?.closest?.('#split-drop [data-side]');
      document.querySelectorAll('#split-drop [data-side]').forEach(el => el.classList.toggle('over', el === side));
      d.side = side?.dataset.side || null;
      return;
    }
    const delta = d.v ? dy : dx;
    // the tab moves along the strip only, a little across for a "lifted" feel
    const across = Math.max(-6, Math.min(6, (d.v ? dx : dy) / 6));
    d.tab.style.transform = d.v ? `translate(${across}px,${delta}px)` : `translate(${delta}px,${across}px)`;
    const center = (d.v ? d.rect.top + d.rect.height / 2 : d.rect.left + d.rect.width / 2) + delta;
    let to = d.others.filter(o => (d.v ? o.r.top + o.r.height / 2 : o.r.left + o.r.width / 2) < center).length;
    // pinned tabs stay in front
    const pinned = d.others.filter(o => o.pinned).length;
    to = d.pinned ? Math.min(to, pinned) : Math.max(to, pinned);
    d.to = to;
    const step = size();
    d.others.forEach((o, i) => {
      // i is the index among the others; i >= from means it was after the tab
      let shift = 0;
      if (i >= d.from && i < to) shift = -step;
      else if (i < d.from && i >= to) shift = step;
      o.el.style.transform = shift ? (d.v ? `translateY(${shift}px)` : `translateX(${shift}px)`) : '';
    });
    // a group chip under the pointer takes the tab into that group
    const chip = document.elementFromPoint(e.clientX, e.clientY)?.closest?.('#tabs [data-group-id]:not(.tab)');
    if (chip !== d.over) { d.over?.classList.remove('tab25-target'); chip?.classList.add('tab25-target'); d.over = chip || null; }
  }

  function splitMode(on, d = drag) {
    d.split = on;
    const drop = $('#split-drop');
    if (on) {
      for (const o of d.others) o.el.style.transform = '';
      d.over?.classList.remove('tab25-target'); d.over = null;
      d.tab.classList.add('tab25-flying');
      if (drop) drop.hidden = false;
      document.body.classList.add('tab-dragging');
      act('split-drag-start');
    } else {
      d.tab.classList.remove('tab25-flying');
      if (drop) { drop.hidden = true; drop.querySelectorAll('.over').forEach(el => el.classList.remove('over')); }
      document.body.classList.remove('tab-dragging');
      act('split-drag-end');
    }
  }

  function finish(cancel) {
    const d = drag; drag = null;
    if (!d?.started) return;
    swallowClick = Date.now();
    try { d.tab.releasePointerCapture(d.pointer); } catch {}
    const cleanup = () => {
      d.tab.classList.remove('tab25-lifted', 'tab25-flying', 'tab25-landing');
      d.tab.style.transform = '';
      for (const o of d.others) { o.el.classList.remove('tab25-slide'); o.el.style.transform = ''; }
      d.over?.classList.remove('tab25-target');
      document.body.classList.remove('tab25-drag');
    };
    if (d.split) {
      const side = !cancel && d.side;
      splitMode(false, d);
      if (side) act('split-create', { id: d.id, side });
      d.tab.classList.add('tab25-landing'); d.tab.style.transform = '';
      setTimeout(cleanup, motion() ? 220 : 0);
      return;
    }
    if (!cancel && d.over) {
      act('group-assign', { id: Number(d.over.dataset.groupId), tabId: d.id });
      cleanup();
      return;
    }
    const to = cancel ? d.from : d.to;
    // glide into the free slot, then put it there for real
    let offset = 0;
    if (to > d.from) { const r = d.others[to - 1].r; offset = d.v ? r.bottom - d.rect.bottom : r.right - d.rect.right; }
    else if (to < d.from) { const r = d.others[to].r; offset = d.v ? r.top - d.rect.top : r.left - d.rect.left; }
    if (cancel) for (const o of d.others) o.el.style.transform = '';
    d.tab.classList.add('tab25-landing');
    d.tab.style.transform = d.v ? `translateY(${offset}px)` : `translateX(${offset}px)`;
    const place = () => {
      if (to !== d.from) {
        const before = d.others[to]?.el || null;
        if (before) list.insertBefore(d.tab, before); else d.others[d.others.length - 1]?.el.after(d.tab);
      }
      // no transition while the DOM order catches up with the transforms
      d.tab.classList.add('tab25-still'); for (const o of d.others) o.el.classList.add('tab25-still');
      cleanup();
      requestAnimationFrame(() => { d.tab.classList.remove('tab25-still'); for (const o of d.others) o.el.classList.remove('tab25-still'); });
      if (to !== d.from) act('tab-move', { id: d.id, before: d.others[to] ? Number(d.others[to].el.dataset.id) : null });
    };
    if (motion()) setTimeout(place, 170); else place();
  }

  addEventListener('pointermove', e => {
    if (!drag || e.pointerId !== drag.pointer) return;
    if (!drag.started) {
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 6) return;
      start(e);
      return;
    }
    e.preventDefault();
    move(e);
  }, true);
  addEventListener('pointerup', e => { if (drag && e.pointerId === drag.pointer) { if (drag.started) e.preventDefault(); drag.started ? finish(false) : (drag = null); } }, true);
  addEventListener('pointercancel', e => { if (drag && e.pointerId === drag.pointer) drag.started ? finish(true) : (drag = null); }, true);
  addEventListener('keydown', e => { if (e.key === 'Escape' && drag?.started) { e.preventDefault(); e.stopPropagation(); finish(true); } }, true);
  addEventListener('blur', () => { if (drag?.started) finish(true); else drag = null; });
  // a drag is not a click on the tab
  addEventListener('click', e => { if (Date.now() - swallowClick < 350 && e.target.closest?.('#tabs')) { e.stopPropagation(); e.preventDefault(); } }, true);
  // the tab hover preview waits until the drag is over
  addEventListener('pointerover', e => { if (drag?.started && e.target.closest?.('#tabs>.tab')) e.stopPropagation(); }, true);
  addEventListener('pointerenter', e => { if (drag?.started) e.stopPropagation(); }, true);
})();
