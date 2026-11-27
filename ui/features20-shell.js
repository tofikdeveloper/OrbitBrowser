(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  let state = null;

  /* ---------- custom look (applies CSS variables to the shell) ---------- */
  let lookSig = '';
  function applyLook(look) {
    const root = document.documentElement;
    const sig = JSON.stringify(look || {});
    if (sig === lookSig) return;
    lookSig = sig;
    const on = Boolean(look?.enabled);
    for (const k of ['tabs', 'address', 'font']) {
      if (on) root.dataset['look' + k[0].toUpperCase() + k.slice(1)] = look[k];
      else delete root.dataset['look' + k[0].toUpperCase() + k.slice(1)];
    }
    root.toggleAttribute('data-look', on);
    root.toggleAttribute('data-look-glass', on && look.glass);
    const props = { '--look-accent': look?.accent, '--look-base': look?.base, '--look-radius': (look?.radius ?? 10) + 'px' };
    for (const [k, v] of Object.entries(props)) on ? root.style.setProperty(k, v) : root.style.removeProperty(k);
  }

  /* ---------- split view: orientation, close one side, vertical divider ---------- */
  const bar = $('#split-bar'), divider = $('#split-divider');
  const mk = (id, title, html, onclick) => { const b = document.createElement('button'); b.id = id; b.title = title; b.setAttribute('aria-label', title); b.innerHTML = html; b.addEventListener('click', onclick); return b; };
  const ICON_H = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M12 4v16"/></svg>';
  const ICON_V = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 12h18"/></svg>';
  let orient, closeLeft, closeRight;
  if (bar) {
    orient = mk('split-orient20', t('Zmień układ podziału'), ICON_V, () => act('split-orientation'));
    closeLeft = mk('split-close-first20', t('Zamknij pierwszą stronę'), '×', () => act('split-close-side', 0));
    closeRight = mk('split-close-second20', t('Zamknij drugą stronę'), '×', () => act('split-close-side', 1));
    closeLeft.className = closeRight.className = 'split-close-side20';
    $('#split-left')?.after(closeLeft);
    $('#split-right')?.after(closeRight);
    $('#split-swap')?.before(orient);
  }
  // Content geometry (matches features13 layout): top of pages and usable height.
  const geometry = () => {
    const top = parseFloat(bar?.style.top || '0') + 32;
    const bottom = state?.downloadShelf ? 80 : 4;
    return { top, height: Math.max(1, innerHeight - top - bottom) };
  };
  if (divider) {
    let resizing = false;
    divider.addEventListener('pointerdown', e => { if (e.button === 0 && state?.x20?.split?.vertical) { resizing = true; } }, true);
    divider.addEventListener('pointermove', e => {
      if (!state?.x20?.split?.vertical) return;
      e.stopImmediatePropagation();
      if (!resizing) return;
      const g = geometry();
      act('split-ratio', (e.clientY - g.top) / Math.max(1, g.height - 8));
    }, true);
    const stop = () => { resizing = false; };
    divider.addEventListener('pointerup', stop, true);
    divider.addEventListener('pointercancel', stop, true);
    divider.addEventListener('keydown', e => {
      if (!state?.x20?.split?.vertical || !['ArrowUp', 'ArrowDown'].includes(e.key)) return;
      e.preventDefault(); e.stopImmediatePropagation();
      act('split-ratio', (state.tools.ratio || .5) + (e.key === 'ArrowDown' ? .05 : -.05));
    }, true);
  }
  function renderSplit(s) {
    const info = s.x20?.split || {};
    const vertical = Boolean(info.vertical);
    document.body.classList.toggle('split-vertical20', vertical && Boolean(info.shown));
    if (orient) {
      orient.innerHTML = vertical ? ICON_H : ICON_V;
      const label = vertical ? t('Podziel obok siebie') : t('Podziel jedna nad drugą');
      orient.title = label; orient.setAttribute('aria-label', label);
    }
    if (divider) divider.setAttribute('aria-orientation', vertical ? 'horizontal' : 'vertical');
    if (divider && info.shown && vertical) {
      const g = geometry();
      const left = parseFloat(bar.style.left || '0');
      divider.style.left = left + 'px';
      divider.style.right = (4 + (s.tools?.inspector?.width || 0)) + 'px';
      divider.style.width = 'auto';
      divider.style.top = (g.top + (g.height - 8) * (s.tools.ratio || .5)) + 'px';
      divider.style.bottom = 'auto';
      divider.style.height = '8px';
    } else if (divider) {
      divider.style.right = ''; divider.style.width = ''; divider.style.height = '';
    }
    // tab strip: mark tabs that belong to the split pair, even when it is hidden
    const pair = info.pair || [];
    for (const tab of document.querySelectorAll('#tabs>.tab')) {
      const id = Number(tab.dataset.id);
      tab.classList.toggle('in-split20', pair.includes(id));
    }
  }

  /* ---------- daily time limit chip on the address bar ---------- */
  const chip = document.createElement('button');
  chip.id = 'time-chip20'; chip.type = 'button'; chip.hidden = true;
  chip.addEventListener('click', () => act('navigate', 'orbit://screen-time'));
  $('#address-form #qr-button')?.before(chip);
  function renderTime(s) {
    const time = s.x20?.time;
    if (!time?.activeHost || !time.activeLimit) { chip.hidden = true; return; }
    const left = Math.max(0, time.activeLimit * 60 - (time.activeSeconds || 0));
    const m = Math.ceil(left / 60);
    chip.hidden = false;
    chip.textContent = left <= 0 ? t('Limit') : `${m} min`;
    chip.classList.toggle('low', left < 300);
    chip.title = `${t('Pozostały czas na')} ${time.activeHost}`;
  }

  function render(s) {
    if (!s) return;
    state = s;
    applyLook(s.x20?.look);
    renderSplit(s);
    renderTime(s);
  }
  api.onState(render);
})();
