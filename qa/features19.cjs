require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert/strict');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features19-${Date.now()}`), shots = path.join(project, 'work', 'shots19'), passed = [], errors = [];
let app, browser, shell, base;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const ok = text => { passed.push(text); console.log('✓', text); };
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch (e) { if (!/context was destroyed|Target closed|navigat/i.test(e.message)) throw e; } await delay(60); } throw new Error('timeout: ' + label); }
const panelPage = () => pages().find(p => p.url().includes('/panels/'));
async function panel(route) { await wait(async () => { const s = await state(); return s.appPanel?.route === route && s.appPanel.ready; }, 'panel ' + route); return panelPage(); }
async function open(url) { await act('navigate', url); await wait(async () => (await state()).tabs.some(t => t.url === url && !t.loading), url); await wait(() => pages().some(p => p.url() === url), 'page ' + url); return pages().find(p => p.url() === url); }
function wav() {
  const rate = 8000, n = rate, buf = Buffer.alloc(44 + n);
  buf.write('RIFF', 0); buf.writeUInt32LE(36 + n, 4); buf.write('WAVEfmt ', 8); buf.writeUInt32LE(16, 16); buf.writeUInt16LE(1, 20); buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(rate, 24); buf.writeUInt32LE(rate, 28); buf.writeUInt16LE(1, 32); buf.writeUInt16LE(8, 34); buf.write('data', 36); buf.writeUInt32LE(n, 40);
  for (let i = 0; i < n; i++) buf[44 + i] = 128 + Math.round(20 * Math.sin(i / rate * 2 * Math.PI * 440));
  return buf;
}
// A Spotify-like player: audio element hidden from the DOM, controlled only through mediaSession.
const player = `<title>Odtwarzacz</title><button id="play">play</button><script>
const a=new Audio('/tone.wav');a.loop=true;window.track=0;window.skips=[];
const meta=()=>{navigator.mediaSession.metadata=new MediaMetadata({title:'Utwór '+track,artist:'Wykonawca'});};
navigator.mediaSession.setActionHandler('nexttrack',()=>{track++;skips.push('next');meta();});
navigator.mediaSession.setActionHandler('previoustrack',()=>{track--;skips.push('prev');meta();});
navigator.mediaSession.setActionHandler('pause',()=>{a.pause();navigator.mediaSession.playbackState='paused';});
navigator.mediaSession.setActionHandler('play',()=>{a.play();navigator.mediaSession.playbackState='playing';});
play.onclick=()=>{a.play();navigator.mediaSession.playbackState='playing';meta();};
</script>`;
const article = `<title>Artykuł testowy</title><body style="font:16px Segoe UI;margin:0;background:#ffffff;color:#222"><header style="background:#0b5cad;color:#fff;padding:14px">Nagłówek</header><main style="padding:20px"><h1>Przykładowy artykuł</h1><p id="en">The quick brown fox jumps over the lazy dog.</p><div id="box" style="background:#f3f3f3;padding:12px">Ramka</div></main><div id="banner" style="position:fixed;bottom:0;left:0;right:0;height:60px;background:#222;color:#fff">Ciasteczka <button>OK</button></div></body>`;
const server = http.createServer((q, r) => {
  if (q.url === '/tone.wav') { r.setHeader('Content-Type', 'audio/wav'); return r.end(wav()); }
  r.setHeader('Content-Type', 'text/html;charset=utf-8');
  if (q.url.startsWith('/player')) return r.end(player);
  if (q.url.startsWith('/article')) return r.end(article);
  r.end(`<title>Strona ${q.url}</title><h1>Strona ${q.url}</h1>`);
});
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(process.env.ORBIT_RUST_EXE || path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9619 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9619'); return true; } catch { return false; } }, 'cdp', 45000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    for (const p of pages()) p.on('pageerror', e => errors.push(e.message));
    browser.contexts()[0].on('page', p => p.on('pageerror', e => errors.push(e.message)));
    await act('preferences', { uiLanguage: 'pl', nativeFrame: false }); // this suite checks the web popups

    // 1. tab search
    const page = await open(base + '/article');
    await act('new-tab'); await open(base + '/jeden');
    await act('new-tab'); await open(base + '/dwa');
    await shell.keyboard.press('Control+Shift+A');
    let search = await panel('tab-search').catch(async () => { await act('tab-search'); return panel('tab-search'); });
    await search.locator('#ts19-input').waitFor({ state: 'visible' });
    assert.equal(await search.locator('.ts19-row').count(), 3);
    await search.locator('#ts19-input').fill('artyk');
    await wait(() => search.locator('.ts19-row').count().then(n => n === 1), 'filtered');
    await search.keyboard.press('Enter');
    await wait(async () => { const s = await state(); return s.appPanel == null && s.tabs.find(t => t.id === s.activeId)?.url === base + '/article'; }, 'tab picked');
    ok('wyszukiwarka kart filtruje po tytule i Enter przełącza kartę');

    // 2. element hiding with the picker
    await act('hide-element'); await delay(400);
    const b = await page.locator('#banner').boundingBox();
    await page.mouse.move(b.x + 300, b.y + 20); await delay(200);
    await page.mouse.click(b.x + 300, b.y + 20);
    await wait(() => page.locator('#banner').isHidden(), 'banner hidden');
    await wait(async () => { try { return Object.values(JSON.parse(await fs.readFile(path.join(profile, 'hidden-elements.json'), 'utf8'))).flat().length === 1; } catch { return false; } }, 'hidden saved');
    assert.equal((await state()).x19.hiddenCount, 1);
    await act('reload'); await wait(async () => !(await state()).tabs.find(t => t.url === base + '/article').loading, 'reloaded');
    await wait(() => page.locator('#banner').isHidden(), 'still hidden after reload');
    await act('hidden-clear');
    await wait(() => page.locator('#banner').isVisible(), 'restored');
    assert.equal((await state()).x19.hiddenCount, 0);
    ok('wybrany element znika, zostaje ukryty po odświeżeniu i można go przywrócić');

    // 3. dark theme without a negative
    await act('page-dark');
    await wait(() => page.evaluate(() => { const c = getComputedStyle(document.body).backgroundColor.match(/\d+/g).map(Number); return c[0] + c[1] + c[2] < 200; }), 'dark');
    const filter = await page.evaluate(() => getComputedStyle(document.documentElement).filter + getComputedStyle(document.body).filter);
    assert.ok(!filter.includes('invert'), filter);
    const header = await page.evaluate(() => getComputedStyle(document.querySelector('header')).color);
    assert.ok(header.includes('255') || header.match(/\d+/g).map(Number).reduce((a, b) => a + b, 0) > 500, 'header text stays light: ' + header);
    await page.screenshot({ path: path.join(shots, 'f19-dark.png') });
    await act('page-dark');
    await wait(() => page.evaluate(() => getComputedStyle(document.body).backgroundColor === 'rgb(255, 255, 255)'), 'light again');
    ok('ciemny motyw przekolorowuje stronę bez filtra negatywu i wyłącza się czysto');

    // 4. creator tools
    await act('devkit'); const devkit = await panel('devkit');
    await devkit.locator('#dk19-ruler').waitFor({ state: 'visible' });
    await act('devkit-color', '#FF8800'); await act('devkit-color', 'red;x'); await act('devkit-color', '#ff8800');
    assert.deepEqual((await state()).x19.colors, ['#ff8800']);
    await wait(() => devkit.locator('#dk19-colors button, #dk19-colors [data-copy]').count().then(n => n >= 1), 'swatch');
    await act('devkit-colors-clear'); assert.deepEqual((await state()).x19.colors, []);
    await act('app-close');
    await act('devkit-mode', 'ruler'); await delay(300);
    assert.equal(await page.evaluate(() => { try { window.__orbitPage19 = null; } catch {} return Object.isFrozen(window.__orbitPage19) && window.__orbitPage19 !== null; }), true, 'page cannot replace the Orbit page API');
    await page.keyboard.press('Escape');
    ok('narzędzia twórcy: panel, walidacja i historia kolorów, linijka, API strony nie do podmiany');

    // 5. page source
    await act('view-source'); const source = await panel('source');
    await wait(() => source.locator('#src19-pre').textContent().then(t => t.includes('Przykładowy artykuł')), 'source text');
    assert.ok((await source.locator('#src19-url').textContent()).includes('/article'));
    await act('app-close');
    ok('podgląd źródła pokazuje kod strony');

    // 6. Spotify-like media controls
    const media = await open(base + '/player');
    await media.click('#play');
    await wait(async () => (await state()).x18.media?.playing === true, 'playing', 15000);
    await wait(async () => (await state()).x19.media?.title === 'Utwór 0', 'metadata', 10000);
    await act('select-tab', (await state()).tabs[0].id);
    await act('media-next');
    await wait(() => media.evaluate(() => window.track === 1), 'next');
    await act('media-prev');
    await wait(() => media.evaluate(() => window.track === 0), 'prev');
    await wait(async () => (await state()).x19.media?.title === 'Utwór 0', 'metadata updated', 10000);
    await shell.locator('#rail-media-toggle').click();
    await wait(() => media.evaluate(() => navigator.mediaSession.playbackState === 'paused'), 'paused via mediaSession');
    ok('odtwarzacz steruje stroną przez mediaSession: następny, poprzedni, pauza');

    // 7. freezing a background tab
    const bg = (await state()).tabs.find(t => t.url === base + '/jeden');
    await act('freeze-tab', bg.id);
    await wait(async () => (await state()).tabs.find(t => t.id === bg.id).frozen === true, 'frozen in background');
    await act('select-tab', bg.id); await delay(800);
    assert.ok(await shell.locator('.frozen-message').first().isVisible());
    await shell.screenshot({ path: path.join(shots, 'f19-frozen.png') });
    await act('thaw-tab', bg.id);
    await wait(async () => (await state()).tabs.find(t => t.id === bg.id).frozen !== true, 'thawed');
    ok('karta w tle zamraża się od razu i pokazuje szron z przyciskiem Odmroź');

    // 8. browser extras
    const count = (await state()).tabs.length;
    await act('duplicate-tab');
    await wait(async () => (await state()).tabs.length === count + 1, 'duplicated');
    await act('mute-tab');
    await wait(async () => { const s = await state(); return s.tabs.find(t => t.id === s.activeId)?.muted === true; }, 'muted');
    await act('translate-selection', false); assert.equal((await state()).x19.translateSelection, false);
    await act('translate-selection', true); assert.equal((await state()).x19.translateSelection, true);
    await shell.locator('#address').click({ button: 'right' });
    const menu = await panel('address-menu');
    assert.equal(await menu.locator('#page-address-menu button').count() >= 5, true);
    await act('app-close');
    ok('duplikowanie, wyciszanie karty, przełącznik tłumaczenia i menu paska adresu');

    // 9. localisation of new copy
    await act('preferences', { uiLanguage: 'en' });
    await wait(() => shell.evaluate(() => document.querySelector('#tab-search-button')?.title === 'Search tabs (Ctrl+Shift+A)'), 'english title');
    await act('preferences', { uiLanguage: 'pl' });
    ok('nowe napisy są przetłumaczone');

    assert.deepEqual(errors, []);
    console.log(`\n${passed.length} passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
