(() => {
 // Hoarfrost: dendritic ice grows from the window edges (thicker in the corners),
 // with six-fold side branches like real frost on glass. The centre stays clear.
 let animation = 0, canvas, ctx, segments = [], stars = [], specks = [], started = 0, W = 0, H = 0;
 let seed = 97123;
 const random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed / 4294967296; };
 const SIXTY = Math.PI / 3;
 function grow(x, y, angle, length, born, depth, width) {
  const steps = Math.max(3, Math.round(length / 6));
  let px = x, py = y, a = angle;
  for (let i = 1; i <= steps; i++) {
   const t = i / steps;
   a += (random() - .5) * .08;
   const nx = px + Math.cos(a) * length / steps, ny = py + Math.sin(a) * length / steps;
   const b = born + t * (.18 + length / 900);
   segments.push({ x: px, y: py, nx, ny, born: b, w: Math.max(.35, width * (1 - t * .7)), a: Math.max(.18, .82 - depth * .2) * (1 - t * .35) });
   if (depth < 3 && i > 1 && i < steps - 1 && random() < (depth ? .42 : .6)) {
    const sub = length * (.18 + random() * .26) * (1 - t * .55);
    const side = random() < .5 ? 1 : -1;
    grow(nx, ny, a + side * SIXTY, sub, b, depth + 1, width * .62);
    if (random() < .55) grow(nx, ny, a - side * SIXTY, sub * (.6 + random() * .35), b, depth + 1, width * .62);
   }
   px = nx; py = ny;
  }
 }
 function star(x, y, r, born, alpha) { stars.push({ x, y, r, born, alpha, rot: random() * SIXTY }); }
 function prepare(host) {
  canvas = host.querySelector('canvas'); ctx = canvas.getContext('2d');
  W = host.clientWidth; H = host.clientHeight;
  const dpr = Math.min(devicePixelRatio || 1, 1.5);
  canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr); ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  segments = []; stars = []; specks = []; seed = 97123;
  const short = Math.min(W, H);
  // Corners: dense fans of long dendrites.
  for (const [cx, cy, base] of [[0, 0, 0], [W, 0, Math.PI / 2], [W, H, Math.PI], [0, H, -Math.PI / 2]]) {
   const n = 7;
   for (let i = 0; i < n; i++) {
    const a = base + (i + .5) / n * Math.PI / 2 + (random() - .5) * .18;
    grow(cx, cy, a, short * (.2 + random() * .2), random() * .12, 0, 2.1);
   }
  }
  // Edges: shorter growth, longer near the corners.
  const perimeter = 2 * (W + H), count = Math.min(70, Math.round(perimeter / 46));
  for (let i = 0; i < count; i++) {
   const p = perimeter * (i + random() * .6) / count;
   let x, y, a, along, size;
   if (p < W) { x = p; y = -2; a = Math.PI / 2; along = p / W; size = W; }
   else if (p < W + H) { x = W + 2; y = p - W; a = Math.PI; along = (p - W) / H; size = H; }
   else if (p < 2 * W + H) { x = W - (p - W - H); y = H + 2; a = -Math.PI / 2; along = (p - W - H) / W; size = W; }
   else { x = -2; y = H - (p - 2 * W - H); a = 0; along = (p - 2 * W - H) / H; size = H; }
   const corner = 1 - Math.min(along, 1 - along) * 2;
   grow(x, y, a + (random() - .5) * .9, short * (.05 + corner * corner * .17 + random() * .05), .05 + random() * .25, 1, 1.4);
  }
  // Loose crystals and rime near the edges.
  for (let i = 0; i < 260; i++) {
   const x = random() * W, y = random() * H, edge = Math.min(x / W, 1 - x / W, y / H, 1 - y / H);
   if (random() > Math.max(0, .9 - edge * 5)) continue;
   star(x, y, 1.5 + random() * (edge < .06 ? 5 : 3), .3 + edge * 2 + random() * .3, .35 + random() * .4);
  }
  for (let i = 0; i < 7000; i++) {
   const x = random() * W, y = random() * H, edge = Math.min(x / W, 1 - x / W, y / H, 1 - y / H);
   if (random() > Math.max(0, 1 - edge * 4.2)) continue;
   specks.push({ x, y, s: .4 + random() * 1.1, born: edge * 1.6 + random() * .3, a: (1 - edge * 3) * (.12 + random() * .3) });
  }
 }
 function drawStar(s, t) {
  ctx.save(); ctx.translate(s.x, s.y); ctx.rotate(s.rot);
  ctx.strokeStyle = `rgba(255,255,255,${s.alpha * t})`; ctx.lineWidth = .7;
  ctx.beginPath();
  for (let k = 0; k < 6; k++) {
   const a = k * SIXTY, ex = Math.cos(a) * s.r * t, ey = Math.sin(a) * s.r * t;
   ctx.moveTo(0, 0); ctx.lineTo(ex, ey);
   const mx = ex * .55, my = ey * .55, b = s.r * .32 * t;
   ctx.moveTo(mx, my); ctx.lineTo(mx + Math.cos(a + SIXTY) * b, my + Math.sin(a + SIXTY) * b);
   ctx.moveTo(mx, my); ctx.lineTo(mx + Math.cos(a - SIXTY) * b, my + Math.sin(a - SIXTY) * b);
  }
  ctx.stroke(); ctx.restore();
 }
 function paint(progress) {
  ctx.clearRect(0, 0, W, H); ctx.lineCap = 'round';
  for (const s of specks) { const a = Math.min(1, Math.max(0, (progress - s.born) * 3)) * s.a; if (a > .01) { ctx.fillStyle = `rgba(240,250,255,${a})`; ctx.fillRect(s.x, s.y, s.s, s.s); } }
  // Soft glow pass, then the crisp crystal.
  for (const pass of [0, 1]) {
   for (const s of segments) {
    const t = Math.min(1, Math.max(0, (progress - s.born) * 4));
    if (!t) continue;
    ctx.strokeStyle = pass ? `rgba(255,255,255,${s.a * t})` : `rgba(196,232,255,${s.a * t * .22})`;
    ctx.lineWidth = pass ? s.w : s.w * 4.5;
    ctx.beginPath(); ctx.moveTo(s.x, s.y); ctx.lineTo(s.x + (s.nx - s.x) * t, s.y + (s.ny - s.y) * t); ctx.stroke();
   }
  }
  for (const s of stars) { const t = Math.min(1, Math.max(0, (progress - s.born) * 3)); if (t) drawStar(s, t); }
 }
 window.OrbitFrost = {
  freeze(host, animate = true) {
   cancelAnimationFrame(animation); prepare(host);
   host.classList.toggle('ice-growing', animate);
   if (!animate) { paint(2); return; }
   started = performance.now();
   const tick = now => { const p = Math.min(2, (now - started) / 900); paint(p); if (p < 2) animation = requestAnimationFrame(tick); };
   animation = requestAnimationFrame(tick);
  },
  stop() { cancelAnimationFrame(animation); }
 };
})();
