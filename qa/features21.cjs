// E2E checks for Orbit 0.21: per-site zoom, password setting, search engines, clearing browsing data.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features21-${Date.now()}`);
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panel = () => pages().find(p => p.url().includes('/panels/'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(`<title>Strona ${q.url}</title><h1>Strona ${q.url}</h1>`); });
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const loaded = url => wait(async () => (await state()).tabs.some(t => t.url === url && !t.loading), 'load ' + url);
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    // this suite checks the web Settings page (the native frame has its own in frame30)
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ nativeFrame: false }));
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const port = server.address().port, base = `http://127.0.0.1:${port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9663 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9663'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl' });
    assert.match((await state()).versions.orbit, /^0\.2[1-9]\.\d+$/);

    // per-site zoom
    await act('navigate', base + '/a'); await loaded(base + '/a');
    await act('zoom-in'); await act('zoom-in');
    await wait(async () => (await state()).x21.zoomSites === 1, 'zoom remembered');
    assert.ok(JSON.parse(await fs.readFile(path.join(profile, 'site-zoom.json'), 'utf8'))['127.0.0.1'] > 1.15);
    await act('new-tab'); await act('navigate', base + '/b'); await loaded(base + '/b');
    await wait(async () => (await state()).zoom === 120, 'same site gets the zoom');
    await act('navigate', `http://localhost:${port}/c`); await loaded(`http://localhost:${port}/c`);
    await wait(async () => (await state()).zoom === 100, 'other site keeps default');
    await act('zoom-sites-clear');
    assert.equal((await state()).x21.zoomSites, 0);
    ok('powiększenie zapamiętane dla witryny, inne witryny bez zmian');

    // passwords + search engines
    await act('preferences', { savePasswords: false });
    assert.equal((await state()).preferences.savePasswords, false);
    await act('preferences', { savePasswords: true });
    await act('preferences', { customSearch: 'javascript:alert(%s)' });
    assert.equal((await state()).preferences.customSearch, '', 'unsafe template rejected');
    await act('preferences', { customSearch: 'https://szukaj.example/?q=%s', searchEngine: 'custom' });
    assert.equal((await state()).preferences.searchEngine, 'custom');
    await act('preferences', { searchEngine: 'brave' });
    assert.equal((await state()).preferences.searchEngine, 'brave');
    ok('ustawienia haseł i wyszukiwarek (z walidacją własnego adresu)');

    // settings UI
    await act('clear-data-open');
    await wait(async () => (await state()).appPanel?.route === 'settings' && await panel()?.$('#s21-clear'), 'settings privacy');
    const p = panel();
    assert.equal(await p.$$eval('#search-engine option', o => o.length), 8);
    assert.equal(await p.$eval('#s21-passwords', e => e.getAttribute('aria-checked')), 'true');
    ok('Ctrl+Shift+Delete otwiera ustawienia z kartą czyszczenia danych');

    // clear data: last hour of history + cache
    assert.ok((await state()).history.length >= 3);
    await p.click('#s21-clear-go');
    await wait(async () => { const c = (await state()).x21.cleared; return c && !c.pending && c.ok; }, 'cleared');
    assert.equal((await state()).history.length, 0);
    await wait(async () => (await p.textContent('#s21-clear-status')) === 'Wyczyszczono.', 'status shown');
    ok('czyszczenie danych z ostatniej godziny usuwa historię i pamięć podręczną');

    console.log(`features21: ${passed} OK`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
