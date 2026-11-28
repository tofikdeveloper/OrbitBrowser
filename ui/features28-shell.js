// Orbit 0.27 — the toolbar: mixer button, privacy grade on the shield,
// sliding pages and Orbit Runner when a page cannot load.
(() => {
  'use strict';
  const api = window.orbit;
  if (!api) return;
  const $ = s => document.querySelector(s);
  const act = (a, v) => api.action(a, v);
  const t = s => window.OrbitI18n?.t(s) || s;
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text !== undefined) n.textContent = text; return n; };
  const glyph = name => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#i-' + name); s.append(u); return s; };
  const rect = n => { const r = n.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
  const O = window.Orbit28;
  let state = null;

  /* ---------------- mixer button ---------------- */
  const shield = $('#protection');
  const mix = el('button', 'icon-button mixer28'); mix.id = 'mixer28'; mix.type = 'button'; mix.hidden = true;
  mix.append(glyph('volume'));
  const eq = el('span', 'mixer28-eq'); eq.append(el('i'), el('i'), el('i')); mix.append(eq);
  mix.addEventListener('click', () => act('mixer28', { rect: rect(mix) }));
  shield?.before(mix);

  /* ---------------- grade chip on the shield ---------------- */
  const chip = el('span', 'g28-chip'); chip.hidden = true; chip.setAttribute('aria-hidden', 'true');
  shield?.append(chip);

  /* ---------------- pages that slide in ---------------- */
  // called just before the new state arrives: slide once the new tab is shown
  let slideDir = null, slideFrom = null;
  window.__orbitSlide28 = dir => { slideDir = dir; slideFrom = state?.activeId; };
  function slide(dir) {
    for (const id of ['#start-page', '#error-page']) {
      const n = $(id);
      if (!n || n.hidden) continue;
      n.classList.remove('slide28-left', 'slide28-right');
      void n.offsetWidth;
      n.classList.add('slide28-' + dir);
      setTimeout(() => n.classList.remove('slide28-' + dir), 320);
    }
  }

  /* ---------------- Orbit Runner ---------------- */
  const errorPage = $('#error-page');
  let game = null;
  const playBtn = el('button', 'runner28-play'); playBtn.type = 'button'; playBtn.id = 'runner28-play';
  playBtn.append(document.createTextNode('🛸 '), el('span', '', t('Zagraj w Orbit Runner')));
  playBtn.addEventListener('click', () => startGame(true));
  errorPage?.append(playBtn);

  function startGame(focus) {
    if (!errorPage) return;
    if (!game) game = makeGame();
    errorPage.classList.add('runner28-on');
    game.show(focus);
  }
  function stopGame() { if (game) game.hide(); errorPage?.classList.remove('runner28-on'); }

  function makeGame() {
    const wrap = el('div', 'runner28'); wrap.id = 'runner28';
    const head = el('div', 'runner28-head');
    const title = el('b', '', 'Orbit Runner');
    const score = el('span', 'runner28-score', '0');
    const best = el('span', 'runner28-best', '');
    head.append(title, score, best);
    const canvas = el('canvas'); canvas.tabIndex = 0; canvas.setAttribute('aria-label', t('Gra Orbit Runner. Strzałki w górę i w dół sterują statkiem, spacja zaczyna grę.'));
    const help = el('p', 'runner28-help', t('↑ ↓ lub mysz — steruj · Spacja — start · Esc — zamknij'));
    const close = el('button', 'icon-button runner28-close'); close.type = 'button'; close.append(glyph('close')); close.setAttribute('aria-label', t('Zamknij grę'));
    close.addEventListener('click', stopGame);
    wrap.append(close, head, canvas, help);
    errorPage.append(wrap);
    const ctx = canvas.getContext('2d');
    let W = 720, H = 300, dpr = 1, raf = 0, running = false, over = false, last = 0;
    let ship, rocks, stars, dust, pts, speed, spawn, target, keys = {};
    const resize = () => {
      W = Math.min(760, Math.max(320, errorPage.clientWidth - 64)); H = Math.round(W * 0.4);
      dpr = devicePixelRatio || 1; canvas.width = W * dpr; canvas.height = H * dpr; canvas.style.width = W + 'px'; canvas.style.height = H + 'px';
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    const reset = () => {
      ship = { x: 80, y: H / 2, vy: 0, r: 11 };
      rocks = []; dust = []; pts = 0; speed = 230; spawn = 0.6; target = null;
      stars = Array.from({ length: 70 }, () => ({ x: Math.random() * W, y: Math.random() * H, z: 0.2 + Math.random() * 0.8 }));
    };
    const accent = () => getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#7c8cff';
    const bestScore = () => state?.x28?.game?.best || 0;
    const showBest = () => { best.textContent = `${t('Rekord')}: ${Math.max(bestScore(), 0)}`; };
    function rock() {
      const r = 10 + Math.random() * 22;
      const sides = 7 + (Math.random() * 4 | 0);
      rocks.push({ x: W + r, y: r + Math.random() * (H - 2 * r), r, vx: speed * (0.8 + Math.random() * 0.5), rot: Math.random() * 6, spin: (Math.random() - 0.5) * 2, shape: Array.from({ length: sides }, () => 0.72 + Math.random() * 0.32) });
    }
    function boom() {
      for (let i = 0; i < 36; i++) { const a = Math.random() * Math.PI * 2, v = 60 + Math.random() * 240; dust.push({ x: ship.x, y: ship.y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, life: 0.6 + Math.random() * 0.6 }); }
    }
    function step(dt) {
      for (const s of stars) { s.x -= speed * s.z * 0.35 * dt; if (s.x < 0) { s.x = W; s.y = Math.random() * H; } }
      for (const d of dust) { d.x += d.vx * dt; d.y += d.vy * dt; d.vx *= 0.97; d.vy *= 0.97; d.life -= dt; }
      dust = dust.filter(d => d.life > 0);
      if (!running) return;
      const up = keys.ArrowUp || keys.KeyW, down = keys.ArrowDown || keys.KeyS;
      if (target != null && !up && !down) ship.vy += Math.max(-1, Math.min(1, (target - ship.y) / 40)) * 1500 * dt;
      if (up) ship.vy -= 1700 * dt;
      if (down) ship.vy += 1700 * dt;
      ship.vy *= Math.pow(0.02, dt);
      ship.y = Math.max(ship.r, Math.min(H - ship.r, ship.y + ship.vy * dt));
      speed += 9 * dt; spawn -= dt;
      if (spawn <= 0) { rock(); spawn = Math.max(0.22, 0.85 - pts / 900) * (0.6 + Math.random() * 0.8); }
      for (const r of rocks) { r.x -= r.vx * dt * (speed / 230); r.rot += r.spin * dt; }
      const before = rocks.length;
      rocks = rocks.filter(r => r.x > -r.r);
      pts += (before - rocks.length) * 5 + dt * 10;
      score.textContent = Math.floor(pts);
      for (const r of rocks) if (Math.hypot(r.x - ship.x, r.y - ship.y) < r.r * 0.86 + ship.r * 0.8) { end(); break; }
      for (let i = 0; i < 2; i++) dust.push({ x: ship.x - 12, y: ship.y + (Math.random() - 0.5) * 6, vx: -120 - Math.random() * 80, vy: (Math.random() - 0.5) * 30, life: 0.25 + Math.random() * 0.2, trail: true });
    }
    function draw() {
      const dark = document.documentElement.dataset.theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches || document.documentElement.classList.contains('dark') || state?.dark;
      const g = ctx.createLinearGradient(0, 0, 0, H);
      g.addColorStop(0, dark ? '#0b0f1e' : '#141a33'); g.addColorStop(1, dark ? '#151a33' : '#232c55');
      ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
      for (const s of stars) { ctx.globalAlpha = 0.3 + s.z * 0.7; ctx.fillStyle = '#fff'; ctx.fillRect(s.x, s.y, s.z * 2, s.z * 2); }
      ctx.globalAlpha = 1;
      const ac = accent();
      for (const d of dust) { ctx.globalAlpha = Math.max(0, d.life * (d.trail ? 2.4 : 1.4)); ctx.fillStyle = d.trail ? ac : '#ffcf7a'; ctx.beginPath(); ctx.arc(d.x, d.y, d.trail ? 2 : 2.6, 0, 7); ctx.fill(); }
      ctx.globalAlpha = 1;
      for (const r of rocks) {
        ctx.save(); ctx.translate(r.x, r.y); ctx.rotate(r.rot);
        ctx.beginPath(); r.shape.forEach((k, i) => { const a = i / r.shape.length * Math.PI * 2; ctx[i ? 'lineTo' : 'moveTo'](Math.cos(a) * r.r * k, Math.sin(a) * r.r * k); }); ctx.closePath();
        const rg = ctx.createRadialGradient(-r.r * 0.3, -r.r * 0.3, 1, 0, 0, r.r); rg.addColorStop(0, '#a69a8f'); rg.addColorStop(1, '#4f4640');
        ctx.fillStyle = rg; ctx.fill(); ctx.strokeStyle = 'rgba(255,255,255,.18)'; ctx.stroke(); ctx.restore();
      }
      if (!over) {
        ctx.save(); ctx.translate(ship.x, ship.y); ctx.rotate(Math.max(-0.4, Math.min(0.4, ship.vy / 900)));
        ctx.shadowColor = ac; ctx.shadowBlur = 18;
        ctx.fillStyle = ac; ctx.beginPath(); ctx.moveTo(16, 0); ctx.lineTo(-11, -10); ctx.lineTo(-6, 0); ctx.lineTo(-11, 10); ctx.closePath(); ctx.fill();
        ctx.shadowBlur = 0; ctx.fillStyle = 'rgba(255,255,255,.85)'; ctx.beginPath(); ctx.ellipse(3, 0, 4, 3, 0, 0, 7); ctx.fill();
        ctx.restore();
      }
      if (!running) {
        ctx.fillStyle = 'rgba(0,0,0,.35)'; ctx.fillRect(0, 0, W, H);
        ctx.fillStyle = '#fff'; ctx.textAlign = 'center'; ctx.font = '700 22px system-ui, "Segoe UI", sans-serif';
        ctx.fillText(over ? `${t('Koniec gry')} · ${Math.floor(pts)}` : 'Orbit Runner', W / 2, H / 2 - 8);
        ctx.font = '500 14px system-ui, "Segoe UI", sans-serif'; ctx.fillStyle = 'rgba(255,255,255,.82)';
        ctx.fillText(t('Naciśnij spację lub kliknij, aby zagrać'), W / 2, H / 2 + 20);
      }
    }
    function loop(now) {
      const dt = Math.min(0.05, (now - (last || now)) / 1000); last = now;
      step(dt); draw();
      raf = requestAnimationFrame(loop);
    }
    function begin() { reset(); over = false; running = true; canvas.focus(); }
    function end() { running = false; over = true; boom(); act('game28', { score: Math.floor(pts) }); setTimeout(showBest, 300); }
    canvas.addEventListener('keydown', e => {
      if (['ArrowUp', 'ArrowDown', 'Space', 'KeyW', 'KeyS'].includes(e.code)) e.preventDefault();
      if (e.code === 'Escape') { stopGame(); return; }
      if (e.code === 'Space' && !running) begin();
      keys[e.code] = true;
    });
    canvas.addEventListener('keyup', e => { keys[e.code] = false; });
    canvas.addEventListener('blur', () => { keys = {}; });
    canvas.addEventListener('pointermove', e => { const r = canvas.getBoundingClientRect(); target = (e.clientY - r.top) * (H / r.height); });
    canvas.addEventListener('pointerleave', () => { target = null; });
    canvas.addEventListener('pointerdown', () => { if (!running) begin(); canvas.focus(); });
    addEventListener('resize', () => { if (raf) resize(); });
    return {
      show(focus) { resize(); reset(); over = false; running = false; showBest(); wrap.hidden = false; if (!raf) { last = 0; raf = requestAnimationFrame(loop); } if (focus) canvas.focus(); },
      hide() { wrap.hidden = true; running = false; cancelAnimationFrame(raf); raf = 0; },
      get running() { return running; },
      _test: { begin, end, get pts() { return pts; }, set pts(v) { pts = v; } },
    };
  }
  window.__orbitRunner28 = () => game;

  /* ---------------- state ---------------- */
  let wasError = false;
  function render(s) {
    if (slideDir && s?.activeId !== slideFrom) { const dir = slideDir; slideDir = null; setTimeout(() => slide(dir), 0); }
    state = s;
    const x = s?.x28;
    if (!x) return;
    const audio = x.audio || [];
    mix.hidden = !audio.length;
    mix.classList.toggle('playing', audio.some(a => a.playing && !a.muted));
    mix.title = t('Mikser dźwięku');
    mix.setAttribute('aria-label', t('Mikser dźwięku'));
    mix.setAttribute('aria-expanded', String(s.appPanel?.route === 'mixer'));
    const g = x.grade;
    chip.hidden = !g;
    if (g) { chip.textContent = g.letter; chip.style.setProperty('--g', O.gradeColor(g.letter)); if (shield) shield.title = `${shield.title.split(' · ')[0]} · ${t('Ocena prywatności')}: ${g.letter}`; }
    const active = s.tabs?.find(tab => tab.id === s.activeId);
    const isError = Boolean(active?.error);
    if (isError && !wasError && navigator.onLine === false) startGame(false);
    if (!isError && wasError) stopGame();
    wasError = isError;
    if (game && !game.running) { const b = $('.runner28-best'); if (b) b.textContent = `${t('Rekord')}: ${x.game?.best || 0}`; }
  }
  // back online: try the page again by itself
  addEventListener('online', () => {
    const active = state?.tabs?.find(tab => tab.id === state.activeId);
    if (active?.error && !game?.running) act('navigate', active.url);
  });
  api.onState(render);
})();
