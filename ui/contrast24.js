// Orbit 0.23.2 — readable text with any colour: text on the accent colour,
// accent-coloured text and body text are adjusted to keep enough contrast.
(() => {
  'use strict';
  const root = document.documentElement;
  const OWN = ['--accent-ink', '--accent', '--accent-soft', '--accent-border', '--text', '--strong', '--muted'];
  const probe = document.createElement('i');
  const rgb = value => {
    if (!value) return null;
    probe.style.color = ''; probe.style.color = value;
    if (!probe.style.color) return null;
    (document.body || root).append(probe);
    const m = getComputedStyle(probe).color.match(/[\d.]+/g); probe.remove();
    if (!m || m.length < 3 || (m.length > 3 && Number(m[3]) < 0.5)) return null;
    return m.slice(0, 3).map(Number);
  };
  const lum = c => { const [r, g, b] = c.map(v => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const ratio = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
  const hex = c => '#' + c.map(v => v.toString(16).padStart(2, '0')).join('');
  const WHITE = [255, 255, 255], INK = [17, 21, 34];
  // moves `color` towards white or black until it reads on `bg`
  const readable = (color, bg, need) => {
    if (ratio(color, bg) >= need) return null;
    const target = lum(bg) < 0.4 ? WHITE : [0, 0, 0];
    for (let t = 0.1; t <= 1.001; t += 0.1) { const c = mix(color, target, t); if (ratio(c, bg) >= need) return c; }
    return target;
  };
  let busy = false, sig = '';
  function fix() {
    if (busy) return; busy = true;
    try {
      for (const p of OWN) root.style.removeProperty(p);
      const css = getComputedStyle(root);
      const bodyBg = document.body && rgb(getComputedStyle(document.body).backgroundColor);
      const bg = rgb(css.getPropertyValue('--bg').trim()) || bodyBg || WHITE;
      const accent = rgb(css.getPropertyValue('--accent').trim());
      const set = {};
      if (accent) {
        // text on accent buttons, badges, chips
        set['--accent-ink'] = ratio(WHITE, accent) >= ratio(INK, accent) ? '#ffffff' : hex(INK);
        // accent-coloured text and icons on the page background
        const better = readable(accent, bg, 3);
        if (better) {
          set['--accent'] = hex(better);
          set['--accent-soft'] = hex(better) + '1f';
          set['--accent-border'] = hex(better) + '5c';
          set['--accent-ink'] = ratio(WHITE, better) >= ratio(INK, better) ? '#ffffff' : hex(INK);
        }
      }
      for (const [name, need] of [['--text', 4.5], ['--strong', 4.5], ['--muted', 3]]) {
        const c = rgb(css.getPropertyValue(name).trim());
        const better = c && readable(c, bg, need);
        if (better) set[name] = hex(better);
      }
      for (const [k, v] of Object.entries(set)) root.style.setProperty(k, v, 'important');
      root.dataset.contrast24 = JSON.stringify(set);
      sig = signature();
    } finally { busy = false; }
  }
  const signature = () => [root.dataset.theme, root.dataset.accent, root.dataset.browserColor, root.dataset.look, root.dataset.incognito, root.style.getPropertyValue('--look-accent'), root.style.getPropertyValue('--look-base'), document.body?.className].join('|');
  let queued = false;
  const later = () => { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; if (signature() !== sig) fix(); }); };
  new MutationObserver(later).observe(root, { attributes: true, attributeFilter: ['data-theme', 'data-accent', 'data-browser-color', 'data-look', 'data-incognito', 'style', 'class'] });
  const start = () => { fix(); if (document.body) new MutationObserver(later).observe(document.body, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] }); };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true }); else start();
  addEventListener('load', () => { sig = ''; later(); });
  window.__orbitContrast24 = () => { fix(); return root.dataset.contrast24; };
})();
