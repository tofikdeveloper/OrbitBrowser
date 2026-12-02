// E2E check for Orbit 0.27: quick answers, the volume mixer, the highlighter,
// the privacy grade, Orbit Runner, achievements and sliding tabs. Fixtures
// only: local pages, a local stand-in for the ECB rates, no real clipboard.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features28-${Date.now()}`);
let app, browser, shell, base;
const rateHits = [];
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panelOf = route => pages().find(p => p.url().startsWith('https://orbit.shell/panels/' + route + '?'));
const tabPage = prefix => pages().find(p => p.url().startsWith(prefix));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(80); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const snap = async (pg, name) => { if (process.env.SHOTS28) await pg.screenshot({ path: path.join(project, 'work', `shot28-${name}.png`) }).catch(() => {}); };
const readJson = async n => JSON.parse(await fs.readFile(path.join(profile, n), 'utf8'));

// a very quiet tone (the tab is also muted while it plays)
function tone() {
  const rate = 8000, n = rate, data = Buffer.alloc(44 + n * 2);
  data.write('RIFF', 0); data.writeUInt32LE(36 + n * 2, 4); data.write('WAVEfmt ', 8); data.writeUInt32LE(16, 16); data.writeUInt16LE(1, 20); data.writeUInt16LE(1, 22);
  data.writeUInt32LE(rate, 24); data.writeUInt32LE(rate * 2, 28); data.writeUInt16LE(2, 32); data.writeUInt16LE(16, 34); data.write('data', 36); data.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) data.writeInt16LE(Math.round(Math.sin(i / rate * 2 * Math.PI * 440) * 600), 44 + i * 2);
  return data;
}
const GIF = Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7', 'base64');
const extra = [];
const page = (title, body) => `<!doctype html><html lang="pl"><head><meta charset="utf-8"><title>${title}</title></head><body style="font:18px/1.6 Georgia,serif;margin:40px;max-width:720px">${body}</body></html>`;
const server = http.createServer((q, r) => {
  const u = new URL(q.url, 'http://x');
  const send = (type, body) => { r.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store' }); r.end(body); };
  if (u.pathname === '/text') return send('text/html; charset=utf-8', page('Artykuł testowy', '<h1>Orbit i gwiazdy</h1><p id="p1">Gwiazdy neutronowe obracają się setki razy na sekundę i są niezwykle gęste.</p><p id="p2">Komety wracają w pobliże Słońca po wielu latach podróży.</p>'));
  if (u.pathname === '/audio') return send('text/html; charset=utf-8', page('Muzyka testowa', '<audio id="a" src="/tone.wav" loop></audio><button id="play" style="font-size:20px" onclick="document.getElementById(\'a\').play()">Graj</button>'));
  if (u.pathname === '/tone.wav') return send('audio/wav', tone());
  if (u.pathname === '/tracker') return send('text/html; charset=utf-8', page('Strona ze śledzeniem', `<p>Ta strona śledzi.</p>${extra.map(e => `<img src="http://${e.host}:${e.port}/p.gif" width="1" height="1" alt="">`).join('')}
<script>const c=document.createElement('canvas');const x=c.getContext('2d');x.fillText('Orbit fp',2,10);c.toDataURL();const g=document.createElement('canvas').getContext('webgl');if(g)g.getParameter(37446);</script>`));
  if (u.pathname === '/rates') { rateHits.push(u.pathname); return send('application/json', JSON.stringify({ amount: 1, base: 'EUR', date: '2026-11-27', rates: { USD: 1.1, PLN: 4.4, GBP: 0.85, JPY: 160, CHF: 0.95 } })); }
  r.writeHead(404); r.end();
});
async function launch(port) {
  app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', ORBIT_TEST_RATES: `${base}/rates`, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1 --autoplay-policy=no-user-gesture-required` }, stdio: 'ignore' });
  await wait(async () => { try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); return true; } catch { return false; } }, 'cdp', 45000);
  shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
  await wait(async () => (await state()).ready, 'ready');
}
async function quit() { try { await browser?.close(); } catch {} app?.kill(); await delay(1500); }
(async () => {
  try {
    await new Promise(r => server.listen(0, '127.0.0.1', r));
    base = `http://127.0.0.1:${server.address().port}`;
    for (const host of ['127.0.0.2', '127.0.0.3', '127.0.0.4', '127.0.0.5']) {
      const s = http.createServer((q, r) => { r.writeHead(200, { 'Content-Type': 'image/gif' }); r.end(GIF); });
      await new Promise(r => s.listen(0, host, r));
      extra.push({ host, port: s.address().port, s });
    }
    await fs.mkdir(profile, { recursive: true });
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ nativeFrame: false, uiLanguage: 'pl', setupComplete: true, showBookmarks: false, theme: 'dark', searchSuggest: false, animations: true }));
    await launch(9676);

    /* ---------- quick answers ---------- */
    await act('new-tab'); await delay(500);
    const ask = async (q, check) => {
      await shell.click('#address'); await shell.keyboard.press('Control+A'); await shell.keyboard.type(q, { delay: 12 });
      return wait(async () => { const it = (await state()).x18.omnibox.items[0]; return it?.kind === 'answer' && check(it) && it; }, 'answer for ' + q);
    };
    await ask('2+2*3', a => a.title === '8');
    const omni = await wait(() => panelOf('omnibox'), 'omnibox');
    await wait(() => omni.evaluate(() => document.querySelector('.a28-row .a28-title')?.textContent === '8'), 'answer row');
    await snap(omni, 'answer-calc');
    await ask('15% z 240', a => a.title === '36');
    await ask('10 km na mile', a => a.title === '6,2137 mi');
    await ask('100 usd na pln', a => a.title === '400 PLN' && a.date === '2026-11-27');
    assert.equal(rateHits.length, 1);
    const time = await ask('godzina w Tokio', a => a.type === 'time' && a.zone === 'Asia/Tokyo');
    assert.equal(time.city, 'Tokio');
    await wait(() => omni.evaluate(() => /^\d{2}:\d{2} · Tokio$/.test(document.querySelector('.a28-row .a28-title')?.textContent || '')), 'time row');
    await snap(omni, 'answer-time');
    ok('the address bar answers sums, percentages, units, currencies (ECB rates) and the time in a city');
    await ask('2^10', a => a.title === '1024');
    await shell.keyboard.press('ArrowDown');
    await wait(async () => (await state()).x18.omnibox.selected === 0, 'selected answer');
    await shell.keyboard.press('Enter');
    await wait(async () => (await state()).x28.copied === '1024', 'copied');
    ok('picking an answer copies it');

    /* ---------- highlighter ---------- */
    await act('navigate', base + '/text');
    let pg = await wait(() => tabPage(base + '/text'), 'text page');
    await pg.locator('#p1').waitFor();
    await delay(600);
    const box = await pg.locator('#p1').boundingBox();
    await pg.mouse.move(box.x + 1, box.y + 12); await pg.mouse.down();
    await pg.mouse.move(box.x + box.width * 0.55, box.y + 12, { steps: 10 }); await pg.mouse.up();
    await wait(() => pg.evaluate(() => document.querySelector('orbit-hl-ui')?.style.display === 'block'), 'highlight bar');
    await snap(pg, 'highlight-bar');
    const selected = await pg.evaluate(() => getSelection().toString());
    const hb = await pg.locator('orbit-hl-ui').boundingBox();
    await pg.mouse.click(hb.x + 6 + 18 + 6 + 9, hb.y + hb.height / 2); // the green dot
    await wait(() => pg.evaluate(() => document.querySelectorAll('orbit-mark[data-orbit-color=green]').length > 0), 'marked');
    const saved = await wait(async () => { const h = await readJson('highlights.json'); return h.length === 1 && h; }, 'saved highlight');
    assert.equal(saved[0].text, selected); assert.equal(saved[0].color, 'green'); assert.equal(saved[0].url, base + '/text');
    await snap(pg, 'highlighted');
    await act('navigate', base + '/text');
    await delay(400);
    pg = await wait(() => tabPage(base + '/text'), 'text page again');
    await wait(() => pg.evaluate(t => [...document.querySelectorAll('orbit-mark')].map(m => m.textContent).join('') === t, selected), 'restored after reload');
    ok('selected text gets a colour bar, is highlighted, saved and comes back after a reload');
    await act('navigate', 'orbit://highlights');
    const hp = await wait(() => panelOf('highlights'), 'highlights page');
    await hp.locator('.h28-item').first().waitFor();
    assert.equal(await hp.locator('.h28-item blockquote').textContent(), selected);
    await snap(hp, 'highlights');
    await hp.click('.h28-item .h28-btn[aria-label="Usuń zakreślenie"]');
    await wait(async () => (await readJson('highlights.json')).length === 0, 'deleted');
    await wait(() => pg.evaluate(() => document.querySelectorAll('orbit-mark').length === 0), 'unmarked on page');
    await act('app-close').catch(() => {});
    ok('orbit://highlights lists highlights by page and deleting one removes it from the page too');

    /* ---------- privacy grade ---------- */
    await act('navigate', base + '/tracker');
    const g = await wait(async () => { const x = (await state()).x28.grade; return x && x.reasons.some(r => r.key === 'fingerprint') && x.reasons.some(r => r.key === 'third') && x; }, 'grade');
    assert.ok(['D', 'E'].includes(g.letter), JSON.stringify(g));
    assert.ok(g.reasons.some(r => r.key === 'http'));
    assert.ok(g.reasons.find(r => r.key === 'fingerprint').kinds.includes('canvas'));
    assert.equal(g.reasons.find(r => r.key === 'third').n, 4);
    assert.equal(await shell.textContent('#protection .g28-chip'), g.letter);
    await act('protection');
    const pp = await wait(() => panelOf('protection'), 'protection popup');
    await wait(() => pp.evaluate(l => document.querySelector('#grade28 .g28-letter')?.textContent === l, g.letter), 'grade in popup');
    assert.ok((await pp.textContent('#grade28')).includes('Próby rozpoznania urządzenia'));
    await snap(pp, 'grade');
    await act('app-close').catch(() => {});
    await act('navigate', base + '/text');
    await wait(async () => (await state()).x28.grade?.letter === 'C', 'plain http page is C');
    ok('every site gets a privacy grade from trackers, other companies, fingerprinting and HTTPS — on the shield and in the popup');

    /* ---------- volume mixer ---------- */
    await act('navigate', base + '/audio');
    pg = await wait(() => tabPage(base + '/audio'), 'audio page');
    await pg.locator('#play').waitFor();
    await act('mute-tab');
    await pg.click('#play');
    const tab = await wait(async () => (await state()).x28.audio.find(a => a.playing), 'playing');
    await shell.locator('#mixer28:not([hidden])').waitFor();
    await shell.click('#mixer28');
    const mx = await wait(() => panelOf('mixer'), 'mixer');
    await mx.locator(`.m28-row[data-tab="${tab.id}"] .m28-range`).waitFor();
    await snap(mx, 'mixer');
    await mx.locator('.m28-range').fill('30');
    await wait(async () => (await state()).x28.audio.find(a => a.id === tab.id)?.volume === 30, 'volume 30');
    await wait(() => pg.evaluate(() => Math.abs(window.__orbitVol28Debug() - 0.3) < 1e-6), 'page volume factor');
    assert.equal(await pg.evaluate(() => document.getElementById('a').volume), 1, 'the page still sees its own volume');
    assert.equal(await pg.evaluate(() => { const a = document.getElementById('a'); a.volume = 0.5; return a.volume; }), 0.5);
    ok('the mixer lists tabs with sound and turns one tab down without the page noticing');
    await act('app-close').catch(() => {});
    await act('navigate', base + '/text');
    await act('navigate', base + '/audio');
    pg = await wait(() => tabPage(base + '/audio'), 'audio again');
    await wait(() => pg.evaluate(() => Math.abs(window.__orbitVol28Debug?.() - 0.3) < 1e-6), 'volume kept for the tab');
    ok('the tab keeps its volume after it opens another page');

    /* ---------- Orbit Runner ---------- */
    await act('navigate', 'http://127.0.0.1:1/');
    await wait(async () => { const st = await state(); return st.tabs.find(t => t.id === st.activeId)?.error; }, 'error page');
    await shell.locator('#runner28-play').waitFor({ state: 'visible' });
    await shell.click('#runner28-play');
    await shell.locator('#runner28 canvas').waitFor({ state: 'visible' });
    await delay(300);
    await snap(shell, 'runner');
    await shell.evaluate(() => { const g = window.__orbitRunner28(); g._test.begin(); });
    await delay(700);
    assert.ok(await shell.evaluate(() => window.__orbitRunner28().running));
    await shell.evaluate(() => { const g = window.__orbitRunner28(); g._test.pts = 150; g._test.end(); });
    await wait(async () => (await state()).x28.game.best === 150, 'best score');
    await wait(async () => (await readJson('achievements.json')).unlocked.pilot, 'pilot unlocked');
    const toast = await wait(() => panelOf('achievement-toast'), 'toast window', 8000);
    await wait(() => toast.evaluate(() => document.querySelector('.t28 b')?.textContent.length > 0), 'toast text');
    await snap(toast, 'toast');
    ok('a page that cannot load offers Orbit Runner, keeps the best score and unlocks an achievement with a toast');

    /* ---------- achievements ---------- */
    await act('navigate', 'orbit://achievements');
    const ap = await wait(() => panelOf('achievements'), 'achievements');
    await ap.locator('.a28-card').first().waitFor();
    assert.equal(await ap.locator('.a28-card').count(), 18);
    const won = await ap.$$eval('.a28-card.won', c => c.map(x => x.dataset.ach));
    for (const id of ['answer1', 'highlight1', 'dj', 'pilot']) assert.ok(won.includes(id), id + ' in ' + won);
    await snap(ap, 'achievements');
    await act('app-close').catch(() => {});
    await act('menu'); const menu = await wait(() => panelOf('menu'), 'menu');
    await menu.locator('[data-orbit28=achievements]').waitFor();
    assert.equal(await menu.locator('[data-orbit28=highlights]').count(), 1);
    await act('app-close').catch(() => {});
    ok('orbit://achievements shows 18 local badges with progress, and the menu links to them and to highlights');

    /* ---------- sliding tabs ---------- */
    await act('new-tab'); await delay(600);
    await shell.evaluate(() => { window.__slides28 = new Set(); const watch = new MutationObserver(m => m.forEach(r => { const c = r.target.className; if (/slide28-/.test(c)) window.__slides28.add(r.target.id + ':' + c.match(/slide28-\w+/)[0]); })); for (const id of ['#start-page', '#error-page']) watch.observe(document.querySelector(id), { attributes: true, attributeFilter: ['class'] }); });
    const s = await state(), idx = s.tabs.findIndex(t => t.id === s.activeId);
    await act('select-tab', s.tabs[idx - 1].id); await delay(500);
    await act('select-tab', s.activeId); await delay(500);
    assert.deepEqual(await shell.evaluate(() => [...window.__slides28].sort()), ['error-page:slide28-left', 'start-page:slide28-right']);
    ok('switching tabs slides the page in from the side the tab is on');
    console.log(`features28: ${passed} checks passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { await quit(); server.close(); extra.forEach(e => e.s.close()); }
})();
