// E2E checks for Orbit 0.23.2: one UI scale when WebView2 would render the
// interface bigger than the window (Windows text size / other monitor),
// address suggestions under the address bar, restoring a hidden bookmarks bar,
// readable text with dark colours, start-up animation — fixtures only.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features24-${Date.now()}`);
const TEXT = 1.25;
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panel = () => pages().find(p => p.url().includes('/panels/') && !p.url().includes('/panels/omnibox') && !p.url().includes('/panels/inspector'));
const overlay = () => pages().find(p => p.url().includes('/panels/omnibox'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(`<title>Strona ${q.url}</title><h1>Strona ${q.url}</h1>`); });
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const loaded = url => wait(async () => (await state()).tabs.some(t => t.url === url && !t.loading), 'load ' + url);
const near = (a, b, tol, label) => assert.ok(Math.abs(a - b) <= tol, `${label}: ${a} vs ${b}`);
const rgbOf = h => { h = h.replace('#', ''); return [0, 2, 4].map(i => parseInt(h.slice(i, i + 2), 16)); };
const lumOf = c => { const [r, g, b] = c.map(v => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (a, b) => { const x = lumOf(rgbOf(a)), y = lumOf(rgbOf(b)); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const shot = name => { if (!process.env.SHOTS24) return; try { execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(project, 'work/screen-rect.ps1'), path.join(project, 'work', `shot24-${name}.png`), String(app.pid)]); } catch {} };
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    const started = Date.now();
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', ORBIT_TEST_SPLASH: '1', ORBIT_TEST_TEXT_SCALE: String(TEXT), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9666 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9666'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { nativeFrame: false }); // this suite measures the web toolbar and its overlays

    // start-up animation: a separate transparent window that goes away by itself
    const first = (await state()).x24;
    if (Date.now() - started < 2000) assert.ok(first.splash || first.splashStage === 3);
    await delay(400); shot('splash'); await delay(700); shot('splash2');
    await wait(async () => { const s = (await state()).x24; return !s.splash && s.splashStage === 3; }, 'splash finished', 8000);
    ok('animacja startowa pojawia się i sama znika');

    await act('preferences', { uiLanguage: 'pl', searchSuggest: false });
    // the interface is pinned to the window scale; the test multiplies it like Windows text size would
    let s = (await state()).x24;
    near(s.rasterScale, s.windowScale * TEXT, 0.01, 'raster scale pinned');
    await wait(async () => Math.abs((await state()).x24.cssScale - TEXT) < 0.02, 'css scale measured');
    ok('Orbit mierzy rzeczywistą skalę interfejsu (symulacja „powiększ tekst” 125%)');

    // pages start exactly under the top bar (no page over the bookmarks bar)
    await act('preferences', { showBookmarks: true });
    await act('navigate', base + '/a'); await loaded(base + '/a');
    const pa = await wait(() => pages().find(p => p.url() === base + '/a'), 'page');
    await wait(async () => {
      const k = (await state()).x24.cssScale;
      const [bottom, total] = await shell.evaluate(() => [document.getElementById('chrome').getBoundingClientRect().bottom, innerHeight]);
      const h = await pa.evaluate(() => innerHeight);
      return Math.abs((total - bottom) * k - h) <= 8;
    }, 'page height matches the space under the top bar');
    shot('scaled');
    ok('strona zaczyna się pod paskiem zakładek przy innej skali');

    // address suggestions sit right under the address bar with its width
    await shell.click('#address'); await shell.keyboard.press('Control+A'); await shell.keyboard.type('Strona', { delay: 30 });
    await wait(async () => (await state()).x18.omnibox.items.length > 0, 'omnibox items');
    const ov = await wait(() => overlay(), 'overlay');
    const form = await shell.evaluate(() => { const r = document.getElementById('address').closest('form,.address,#address-form')?.getBoundingClientRect() || document.getElementById('address').getBoundingClientRect(); return r.width; });
    await wait(async () => { const w = await ov.evaluate(() => innerWidth); return Math.abs(w - Math.max(form, 320 / TEXT)) <= 12; }, 'overlay width follows the address bar');
    shot('omnibox');
    await shell.keyboard.press('Escape');
    ok('podpowiedzi adresu mają szerokość i pozycję paska adresu');

    // hidden bookmarks bar comes back: right click on the top bar, Orbit menu and Ctrl+Shift+B
    await act('preferences', { showBookmarks: false });
    await wait(async () => !(await state()).preferences.showBookmarks, 'bar hidden');
    const spot = await shell.evaluate(() => { const r = document.querySelector('#chrome .toolbar').getBoundingClientRect(); for (let x = r.right - 40; x > r.left; x -= 6) { const e = document.elementFromPoint(x, r.top + r.height / 2); if (e && e.closest('#chrome') && !e.closest('button,input,a,[role=button]')) return [x, r.top + r.height / 2]; } return [r.left + r.width / 2, r.top + 4]; });
    await shell.mouse.click(spot[0], spot[1], { button: 'right' });
    await wait(async () => (await state()).appPanel?.route === 'bookmark-menu', 'bar menu from top bar');
    const menu = await wait(() => panel(), 'menu page');
    await wait(() => menu.$('[role=menuitemcheckbox]'), 'toggle item');
    await menu.click('[role=menuitemcheckbox]');
    await wait(async () => (await state()).preferences.showBookmarks, 'bar shown again');
    await act('navigate', 'orbit://menu'); await wait(async () => (await state()).appPanel?.route === 'menu', 'orbit menu');
    const m2 = await wait(() => panel(), 'menu panel');
    await wait(async () => (await m2.$$eval('button', b => b.map(x => x.textContent))).some(t => t.includes('pasek zakładek')), 'menu row');
    await m2.evaluate(() => [...document.querySelectorAll('button')].find(b => b.textContent.includes('pasek zakładek')).click());
    await wait(async () => !(await state()).preferences.showBookmarks, 'hidden from menu');
    await act('bm22-toggle-bar');
    await wait(async () => (await state()).preferences.showBookmarks, 'shown again');
    ok('ukryty pasek zakładek można przywrócić (prawy klik na górnym pasku, menu Orbit, Ctrl+Shift+B)');

    // readable text with dark and light accents
    await act('navigate', 'orbit://settings'); await wait(async () => (await state()).appPanel?.route === 'settings', 'settings');
    const sp = await wait(() => panel(), 'settings panel');
    await wait(() => sp.$('#s24-anim'), 'animation switch');
    assert.equal(await sp.$eval('#s24-anim', e => e.getAttribute('aria-checked')), 'true');
    await sp.$eval('#s24-anim', e => e.click());
    await wait(async () => (await state()).preferences.startupAnimation === false, 'animation off');
    await sp.$eval('#s24-anim', e => e.click());
    await wait(async () => (await state()).preferences.startupAnimation === true, 'animation on');
    ok('animację startową można wyłączyć w ustawieniach');
    const check = accent => sp.evaluate(a => {
      window.__t24 ||= new CSSStyleSheet(); document.adoptedStyleSheets = [...document.adoptedStyleSheets.filter(x => x !== window.__t24), window.__t24];
      window.__t24.replaceSync(`html:root:root[data-theme]{--accent:${a}!important}`);
      const set = JSON.parse(window.__orbitContrast24());
      const css = getComputedStyle(document.documentElement);
      return { set, ink: css.getPropertyValue('--accent-ink').trim(), accent: css.getPropertyValue('--accent').trim(), btn: getComputedStyle(document.querySelector('.button.primary') || document.body).color };
    }, accent);
    await act('preferences', { theme: 'dark' }); await delay(400);
    const darkOnDark = await check('#1b2a5c');
    assert.ok(darkOnDark.set['--accent'], 'dark accent lifted on a dark background');
    assert.ok(contrast(darkOnDark.ink, darkOnDark.accent) >= 4.5, 'ink readable on lifted accent');
    await act('preferences', { theme: 'light' }); await delay(400);
    const pale = await check('#ffe680');
    assert.equal(pale.ink, '#111522');
    const deep = await check('#123a7a');
    assert.equal(deep.ink, '#ffffff');
    await sp.evaluate(() => { document.adoptedStyleSheets = document.adoptedStyleSheets.filter(x => x !== window.__t24); window.__orbitContrast24(); });
    ok('tekst na przyciskach i kolor akcentu dostosowują kontrast do jasności koloru');

    // the side panel grip exists
    assert.ok(await shell.$('#social-drawer .sd24-grip'));
    ok('panel boczny ma uchwyt do zmiany szerokości');

    await fs.writeFile(path.join(project, 'work/features24-tests.json'), JSON.stringify({ version: (await state()).versions.orbit, passed }, null, 2));
    console.log(`features24: ${passed} checks passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { server.close(); if (browser) await browser.close().catch(() => {}); if (app) app.kill(); }
})();
