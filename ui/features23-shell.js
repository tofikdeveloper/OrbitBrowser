// Orbit 0.23 — back/forward history on right click or long press, inspector header.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const act = (a, v) => api.action(a, v);
  const rect = b => { const r = b.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
  for (const dir of ['back', 'forward']) {
    const b = document.getElementById(dir); if (!b) continue;
    const open = () => { if (!b.disabled) act('nav23', { dir, rect: rect(b) }); };
    b.addEventListener('contextmenu', e => { e.preventDefault(); e.stopPropagation(); open(); }, true);
    let timer = 0, long = false;
    b.addEventListener('pointerdown', e => { if (e.button !== 0) return; long = false; timer = setTimeout(() => { long = true; open(); }, 480); });
    for (const ev of ['pointerup', 'pointerleave', 'pointercancel']) b.addEventListener(ev, () => clearTimeout(timer));
    b.addEventListener('click', e => { if (long) { e.stopImmediatePropagation(); e.preventDefault(); long = false; } }, true);
  }
  // the real size of a CSS pixel here, so popups line up on every screen
  let scaleTimer = 0;
  const reportScale = () => { clearTimeout(scaleTimer); scaleTimer = setTimeout(() => act('ui-scale23', { w: innerWidth }), 120); };
  addEventListener('resize', reportScale); reportScale();
  // right click on an empty part of the top bar: bookmarks bar menu (show/hide)
  document.addEventListener('contextmenu', e => {
    const top = document.getElementById('chrome')?.getBoundingClientRect();
    if (!top || e.clientY > top.bottom || e.defaultPrevented || e.target.closest('input,textarea,[contenteditable],#bookmarks-bar,.bm22-bar')) return;
    e.preventDefault(); act('bm22-menu', { at: [e.clientX, e.clientY], kind: 'bar' });
  });
  // side panels can be made wider or narrower by dragging their right edge
  for (const id of ['social-drawer', 'known-drawer']) {
    const drawer = document.getElementById(id); if (!drawer || drawer.querySelector('.sd24-grip')) continue;
    const grip = document.createElement('div'); grip.className = 'sd24-grip'; grip.setAttribute('role', 'separator'); grip.setAttribute('aria-orientation', 'vertical');
    grip.title = 'Przeciągnij, aby zmienić szerokość panelu';
    let start = null, frame = 0, last = 0;
    grip.addEventListener('pointerdown', e => { if (e.button !== 0) return; e.preventDefault(); grip.setPointerCapture(e.pointerId); start = [e.clientX, drawer.getBoundingClientRect().width]; grip.classList.add('drag'); });
    grip.addEventListener('pointermove', e => { if (!start) return; last = start[1] + e.clientX - start[0]; if (!frame) frame = requestAnimationFrame(() => { frame = 0; act('social-width23', { w: last }); }); });
    const end = e => { if (!start) return; start = null; grip.classList.remove('drag'); cancelAnimationFrame(frame); frame = 0; if (last) act('social-width23', { w: last, done: true }); last = 0; };
    grip.addEventListener('pointerup', end); grip.addEventListener('pointercancel', end);
    grip.addEventListener('dblclick', () => act('social-width23', { w: 860, done: true }));
    drawer.append(grip);
  }
  api.onState(s => {
    const name = document.querySelector('#devtools-rail .dt19-title strong');
    if (name) name.textContent = s.x23?.inspector ? 'Inspektor Orbit' : 'Narzędzia deweloperskie';
    document.body.classList.toggle('immersive23', Boolean(s.x23?.fullscreen));
  });
})();
