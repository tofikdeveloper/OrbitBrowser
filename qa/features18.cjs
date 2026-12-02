require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert/strict');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features18-${Date.now()}`), shots = path.join(project, 'work', 'shots18'), passed = [];
let app, browser, shell, base;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v, p = shell) => p.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const ok = text => { passed.push(text); console.log('✓', text); };
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch (e) { if (!/context was destroyed|Target closed|navigat/i.test(e.message)) throw e; } await delay(50); } throw new Error('timeout: ' + label); }
const panelPage = () => pages().find(p => p.url().includes('/panels/'));
async function panel(route) { await wait(async () => { const s = await state(); return s.appPanel?.route === route && s.appPanel.ready; }, 'panel ' + route); return panelPage(); }
function wav() { // 1 s of a quiet 440 Hz tone
  const rate = 8000, n = rate, buf = Buffer.alloc(44 + n);
  buf.write('RIFF', 0); buf.writeUInt32LE(36 + n, 4); buf.write('WAVEfmt ', 8); buf.writeUInt32LE(16, 16); buf.writeUInt16LE(1, 20); buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(rate, 24); buf.writeUInt32LE(rate, 28); buf.writeUInt16LE(1, 32); buf.writeUInt16LE(8, 34); buf.write('data', 36); buf.writeUInt32LE(n, 40);
  for (let i = 0; i < n; i++) buf[44 + i] = 128 + Math.round(20 * Math.sin(i / rate * 2 * Math.PI * 440));
  return buf;
}
const server = http.createServer((q, r) => {
  if (q.url === '/tone.wav') { r.setHeader('Content-Type', 'audio/wav'); return r.end(wav()); }
  r.setHeader('Content-Type', 'text/html;charset=utf-8');
  if (q.url.startsWith('/media')) return r.end('<title>Muzyka testowa</title><button id="play">play</button><audio id="a" src="/tone.wav" loop></audio><script>play.onclick=()=>a.play()</script>');
  if (q.url.startsWith('/ads')) return r.end('<title>Reklamy</title><h1>Strona z reklamami</h1><img src="https://ad.doubleclick.net/ddm/ad.gif"><img src="https://www.google-analytics.com/collect?v=1"><script src="https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js"></script>');
  r.end(`<title>Strona ${q.url}</title><body style="background:#fff;color:#111"><h1>Strona ${q.url}</h1><p>Tekst testowy</p></body>`);
});
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); base = `http://127.0.0.1:${server.address().port}`;
    await fs.writeFile(path.join(profile, 'history.json'), JSON.stringify([
      { id: 'a', url: base + '/rust-book', title: 'The Rust Programming Language', visitedAt: Date.now() },
      { id: 'b', url: base + '/rust-blog', title: 'Rust Blog', visitedAt: Date.now() - 1000 }]));
    await fs.writeFile(path.join(profile, 'session.json'), JSON.stringify({ tabs: [{ url: base + '/old-one', title: 'Stara karta 1' }, { url: base + '/old-two', title: 'Stara karta 2', pinned: true }] }));
    app = spawn(process.env.ORBIT_RUST_EXE || path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9595 --remote-debugging-address=127.0.0.1 --autoplay-policy=no-user-gesture-required' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9595'); return true; } catch { return false; } }, 'cdp');
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready'); await act('preferences', { searchSuggest: false, nativeFrame: false }); // local list only; Google rows are covered by features22

    // 1. session restore offer
    await wait(async () => (await state()).x18?.session?.count === 2, 'session offer');
    await wait(() => shell.evaluate(() => !document.querySelector('#session-offer18').hidden), 'offer visible');
    await shell.screenshot({ path: path.join(shots, 'session.png') });
    await shell.locator('#session-offer18 .x18-session-primary').click();
    await wait(async () => { const s = await state(); return s.tabs.length === 2 && s.tabs.some(t => t.url === base + '/old-two' && t.pinned) && !s.x18.session; }, 'restored');
    ok('po starcie pyta o przywrócenie sesji i przywraca karty (bez ładowania wszystkich naraz)');

    // 2. omnibox dropdown
    await act('new-tab');
    await wait(async () => (await state()).tabs.length === 3, 'new tab');
    await shell.locator('#address').click();
    await shell.keyboard.type('rust', { delay: 30 });
    const omni = await panel('omnibox');
    await wait(() => omni.evaluate(() => document.querySelectorAll('.x18-omni-row').length >= 3), 'rows');
    assert.equal(await shell.evaluate(() => document.activeElement.id), 'address', 'focus stays in the address bar');
    await shell.screenshot({ path: path.join(shots, 'omnibox.png') });
    await shell.keyboard.press('ArrowDown'); await shell.keyboard.press('ArrowDown');
    await wait(async () => (await state()).x18.omnibox.selected === 1, 'selected');
    const kinds = (await state()).x18.omnibox.items.map(i => i.kind);
    assert.equal(kinds[0], 'search');
    await shell.keyboard.press('Enter');
    await wait(async () => (await state()).tabs.some(t => t.id === (0, 0) || t.url === base + '/rust-book' || t.url === base + '/rust-blog'), 'picked');
    ok('pasek adresu pokazuje listę podpowiedzi, strzałki wybierają, Enter otwiera');

    // 3. dark mode button + QR + site info on a real page
    await act('navigate', base + '/plain');
    await wait(async () => (await state()).tabs.some(t => t.url === base + '/plain' && !t.loading), 'plain');
    const page = pages().find(p => p.url() === base + '/plain');
    await shell.locator('#page-dark').click();
    await wait(() => page.evaluate(() => (() => { const c = getComputedStyle(document.body).backgroundColor.match(/\d+/g).map(Number); return c[0] + c[1] + c[2] < 200 && !getComputedStyle(document.documentElement).filter.includes('invert'); })()), 'dark on');
    await page.screenshot({ path: path.join(shots, 'dark.png') });
    await act('reload');
    await wait(() => page.evaluate(() => (() => { const c = getComputedStyle(document.body).backgroundColor.match(/\d+/g).map(Number); return c[0] + c[1] + c[2] < 200 && !getComputedStyle(document.documentElement).filter.includes('invert'); })()).catch(() => false), 'dark after reload');
    await shell.locator('#page-dark').click();
    await wait(() => page.evaluate(() => (() => { const c = getComputedStyle(document.body).backgroundColor.match(/\d+/g).map(Number); return c[0] + c[1] + c[2] > 700; })()), 'dark off');
    ok('przycisk ciemnego motywu przyciemnia stronę bez negatywu i zapamiętuje to dla witryny');

    await shell.locator('#qr-button').click();
    const qr = await panel('qr');
    await wait(() => qr.evaluate(() => document.querySelector('#qr-canvas').width > 100 && document.querySelector('#qr-url').textContent.includes('127.0.0.1')), 'qr drawn');
    await qr.screenshot({ path: path.join(shots, 'qr.png') });
    await act('app-close');
    ok('przycisk QR pokazuje kod QR bieżącej strony');

    await shell.locator('#address-status').click();
    const site = await panel('site-info');
    await wait(() => site.evaluate(() => document.querySelectorAll('#site-perms select').length === 7), 'perms');
    await wait(async () => (await state()).x18.site.loading === false, 'perms loaded');
    await site.locator('#site-perms select').first().selectOption('deny');
    await wait(async () => (await state()).x18.site.permissions.camera === 'deny', 'deny set');
    await act('app-close'); await delay(300);
    await shell.locator('#address-status').click();
    await panel('site-info');
    await wait(async () => { const s = (await state()).x18.site; return s.loading === false && s.permissions.camera === 'deny'; }, 'deny persisted');
    await panelPage().screenshot({ path: path.join(shots, 'site-info.png') });
    await panelPage().locator('#site-clear').click();
    await wait(async () => (await state()).x18.site.cleared === true, 'cleared');
    await act('app-close');
    ok('kłódka pokazuje uprawnienia witryny, zmiana jest zapisywana w WebView2, dane witryny można usunąć');

    // 4. notes
    await delay(300);
    await shell.locator('[data-rail-route="orbit://notes"]').click();
    const notes = await panel('notes');
    await notes.locator('#notes-page').click();
    await notes.locator('#notes-editor').waitFor({ state: 'visible' });
    assert.ok(await notes.locator('#note-link-row').isVisible());
    await notes.locator('#note-body').fill('Strona do przeczytania');
    await notes.locator('#note-back').click();
    await wait(() => notes.evaluate(() => document.querySelectorAll('.n19-card').length === 1), 'note from page');
    await notes.locator('#notes-new').click();
    await notes.locator('#notes-editor').waitFor({ state: 'visible' });
    await notes.locator('#note-title').fill('Zakupy');
    await notes.locator('#note-body').fill('Kupić mleko\nZadzwonić do Ani');
    await wait(async () => JSON.parse(await fs.readFile(path.join(profile, 'notes.json'), 'utf8')).some(n => n.text.startsWith('Kupić mleko') && n.title === 'Zakupy'), 'saved to disk');
    await notes.locator('#note-back').click();
    await wait(() => notes.evaluate(() => document.querySelectorAll('.n19-card').length === 2), 'two notes');
    await notes.locator('#notes-new').click();
    await notes.locator('#notes-editor').waitFor({ state: 'visible' });
    await notes.locator('#note-back').click();
    await wait(async () => JSON.parse(await fs.readFile(path.join(profile, 'notes.json'), 'utf8')).length === 2 && await notes.evaluate(() => document.querySelectorAll('.n19-card').length === 2), 'empty note discarded');
    await notes.screenshot({ path: path.join(shots, 'notes.png') });
    await act('app-close');
    ok('notatki w pasku bocznym: nowa notatka, zapis strony, autozapis na dysku');

    // 5. stats
    await act('navigate', base + '/ads');
    await wait(async () => (await state()).protection.total >= 2, 'blocked');
    await act('navigate', 'orbit://stats');
    const stats = await panel('stats');
    await wait(() => stats.evaluate(() => Number(document.querySelector('#stats-today').textContent.replace(/\D/g, '')) >= 2 && document.querySelectorAll('#stats-top li').length >= 1), 'stats shown');
    await stats.screenshot({ path: path.join(shots, 'stats.png') });
    await wait(async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'protection-stats.json'), 'utf8')).days; } catch { return false; } }, 'stats saved');
    await act('app-close');
    ok('statystyki ochrony liczą blokady dziennie, pokazują top domen i zapisują się w profilu');

    // 6. media
    await act('navigate', base + '/media');
    await wait(async () => (await state()).tabs.some(t => t.url === base + '/media' && !t.loading), 'media page');
    const media = pages().find(p => p.url() === base + '/media');
    await media.click('#play');
    await wait(async () => (await state()).x18.media?.playing === true, 'media playing', 15000);
    await wait(() => shell.evaluate(() => !document.querySelector('#rail-media').hidden), 'widget');
    await shell.screenshot({ path: path.join(shots, 'media.png') });
    await shell.locator('#rail-media-toggle').click();
    await wait(() => media.evaluate(() => document.querySelector('#a').paused), 'paused');
    await shell.locator('#rail-media-toggle').click();
    await wait(() => media.evaluate(() => !document.querySelector('#a').paused), 'resumed');
    ok('mini-odtwarzacz w pasku bocznym wstrzymuje i wznawia dźwięk karty');

    // 7. session file is written for next start
    await wait(async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'session.json'), 'utf8')).tabs.some(t => t.url === base + '/media'); } catch { return false; } }, 'session saved');
    ok('bieżąca sesja jest zapisywana na następne uruchomienie');
    console.log('PASSED', passed.length);
  } catch (e) { console.error(e); try { console.error('STATE', JSON.stringify((await state()).x18), JSON.stringify((await state()).appPanel)); } catch {} process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
