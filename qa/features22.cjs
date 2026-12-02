// E2E checks for Orbit 0.22: bookmarks bar with folders after import, folder drop-down,
// bookmark right-click menu, folder rename/delete, + button, address suggestions over panels.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features22-${Date.now()}`), importRoot = path.join(profile, 'import-root');
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const ui = () => act('ui-state');
const panel = () => pages().find(p => p.url().includes('/panels/') && !p.url().includes('/panels/omnibox'));
const overlay = () => pages().find(p => p.url().includes('/panels/omnibox'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(`<title>Strona ${q.url}</title><h1>Strona ${q.url}</h1>`); });
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const loaded = url => wait(async () => (await state()).tabs.some(t => t.url === url && !t.loading), 'load ' + url);
const barTexts = () => shell.evaluate(() => [...document.querySelectorAll('#bm22 .bm22-item')].map(b => b.className.split(' ')[1] + ':' + b.textContent));
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    execFileSync('python', [path.join(__dirname, 'fixture20.py'), importRoot]);
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_IMPORT_ROOT: importRoot, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9664 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9664'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { nativeFrame: false }); // this suite checks the web menus, which stay when the native frame is off
    await act('preferences', { uiLanguage: 'pl', searchSuggest: false });
    assert.match((await state()).versions.orbit, /^0\.2[2-9]\.\d+$/);
    assert.equal((await state()).preferences.searchSuggest, false);
    await act('navigate', base + '/a'); await loaded(base + '/a');

    // empty bar shows the hint and the + button
    assert.equal((await ui()).bar22.length, 0);
    assert.equal(await shell.$eval('#bm22-empty', e => e.hidden), false);
    assert.equal(await shell.$eval('#bm22-add', e => e.hidden), false);
    ok('pusty pasek pokazuje podpowiedź i przycisk +');

    // import keeps folders and shows them on the bar
    await act('import-sources'); const src = (await state()).import.sources[0];
    await act('import-scan', src.id); await act('import-run', { id: src.id, bookmarks: true, history: true, sessions: false, shortcuts: false });
    await wait(async () => (await ui()).bar22.some(e => e.kind === 'folder'), 'bar folder after import');
    const bar = (await ui()).bar22, gry = bar.find(e => e.kind === 'folder');
    assert.equal(gry.title, 'Gry'); assert.equal(gry.count, 2);
    assert.ok(bar.filter(e => e.kind === 'link').length >= 2);
    await wait(async () => (await barTexts()).includes('folder:Gry'), 'folder button rendered');
    assert.equal(await shell.$eval('#bm22-empty', e => e.hidden), true);
    ok('po imporcie pasek pokazuje zakładki i foldery (Gry: 2)');

    // folder drop-down
    await shell.click('#bm22 .bm22-item.folder');
    await wait(async () => (await state()).appPanel?.route === 'bookmark-folder', 'folder popup');
    const fp = await wait(() => panel(), 'folder panel');
    await wait(async () => (await fp.$$('#page-bookmark-folder .bm22-row.link')).length === 2, 'folder rows');
    assert.equal((await state()).x22.menu.items.length, 2);
    await act('app-close');
    ok('kliknięcie folderu otwiera listę jego zakładek');

    // right-click menu on a link and on the bar
    const link = bar.find(e => e.kind === 'link');
    await act('bm22-menu', { at: [100, 80], kind: 'link', url: link.url });
    await wait(async () => (await state()).appPanel?.route === 'bookmark-menu', 'link menu');
    assert.equal((await state()).x22.ctx.url, link.url);
    const mp = await wait(() => panel(), 'menu panel');
    await wait(async () => (await mp.$$('#page-bookmark-menu .bm22-ctx button')).length >= 8, 'menu buttons');
    await act('app-close');
    await act('bm22-menu', { at: [400, 80], kind: 'bar' });
    await wait(async () => (await state()).x22.ctx?.kind === 'bar', 'bar menu');
    assert.equal((await state()).x22.ctx.canAdd, true, 'current page can be added');
    await act('app-close');
    ok('menu prawego przycisku dla zakładki i paska');

    // rename and delete the folder
    await act('bm22-folder-rename', { path: gry.path, name: 'Gierki' });
    await wait(async () => (await ui()).bar22.some(e => e.kind === 'folder' && e.title === 'Gierki' && e.count === 2), 'renamed');
    const renamed = (await ui()).bar22.find(e => e.title === 'Gierki');
    await act('bm22-folder-delete', renamed.path);
    await wait(async () => !(await ui()).bar22.some(e => e.kind === 'folder'), 'deleted');
    ok('zmiana nazwy i usuwanie folderu');

    // + adds the current page; new folder from the menu
    const before = (await state()).bookmarks.length;
    await shell.click('#bm22-add');
    await wait(async () => (await state()).bookmarks.length === before + 1, 'page added');
    assert.ok((await ui()).bar22.some(e => e.url === base + '/a'));
    await act('new-tab'); await act('navigate', base + '/b'); await loaded(base + '/b');
    await act('bm22-folder-new', 'Nowy');
    await wait(async () => (await ui()).bar22.some(e => e.kind === 'folder' && e.title === 'Nowy' && e.count === 1), 'new folder');
    ok('przycisk + i nowy folder z bieżącą stroną');

    // toggle bar from the menu
    await act('bm22-toggle-bar');
    assert.equal((await state()).preferences.showBookmarks, false);
    await act('bm22-toggle-bar');
    assert.equal((await state()).preferences.showBookmarks, true);
    ok('pokazywanie/ukrywanie paska z menu');

    // address suggestions stay visible over the settings panel
    await act('navigate', 'orbit://settings');
    await wait(async () => (await state()).appPanel?.route === 'settings', 'settings open');
    await wait(async () => await panel()?.$('#s22-suggest'), 'suggest switch');
    assert.equal(await panel().$eval('#s22-suggest', e => e.getAttribute('aria-checked')), 'false');
    await shell.click('#address'); await shell.keyboard.press('Control+A'); await shell.keyboard.type('Strona', { delay: 40 });
    await wait(async () => (await state()).x18.omnibox.items.length > 0, 'omnibox items');
    const ov = await wait(() => overlay(), 'overlay page');
    await wait(async () => (await ov.$$('.x18-omni-row')).length > 0, 'overlay rows');
    assert.equal((await state()).appPanel?.route, 'settings', 'settings stay open');
    await shell.keyboard.press('Escape'); await act('app-close');
    ok('podpowiedzi adresu widoczne nad otwartymi ustawieniami');

    // the bookmark menu closes when clicking elsewhere, also on the new tab page in the shell
    await act('new-tab');
    await wait(async () => !(await shell.$eval('#start-page', e => e.hidden)), 'new tab page');
    const item = await shell.locator('#bm22 .bm22-item.link').first().boundingBox();
    await shell.mouse.click(item.x + 10, item.y + 8, { button: 'right' });
    await wait(async () => (await state()).appPanel?.route === 'bookmark-menu', 'menu from new tab');
    await shell.mouse.click(600, 500);
    await wait(async () => !(await state()).appPanel, 'menu closed by outside click');
    await shell.click('#bm22 .bm22-item.folder');
    await wait(async () => (await state()).appPanel?.route === 'bookmark-folder', 'folder open');
    await shell.click('#bm22 .bm22-item.folder');
    await wait(async () => !(await state()).appPanel, 'folder closed by second click');
    ok('menu zakładek zamyka się kliknięciem obok (także na nowej karcie)');

    // browser menu: every row has an icon and is translated
    await act('preferences', { uiLanguage: 'en' });
    await act('navigate', 'orbit://menu'); await wait(async () => (await state()).appPanel?.route === 'menu', 'menu');
    const rows = await wait(async () => { const r = await panel().$$eval('#browser-menu .menu-row', rs => rs.filter(r => r.offsetParent).map(r => [r.textContent.trim(), Boolean(r.querySelector('svg'))])); return r.some(x => x[0] === 'Print…') && r.every(x => x[1]) && r; }, 'menu icons');
    assert.ok(!rows.some(x => /Drukuj|Podzielony|Zrzut/.test(x[0])), JSON.stringify(rows));
    await act('app-close');
    await act('navigate', 'orbit://screen-time'); await wait(async () => (await state()).appPanel?.route === 'screen-time', 'screen time');
    await wait(async () => (await shell.textContent('#app-title')) === 'Time on sites', 'panel title');
    const centre = await wait(async () => panel().evaluate(() => { const b = document.querySelector('#page-screen-time').getBoundingClientRect(); return Math.abs(b.left - (innerWidth - b.right)) < 24; }), 'centred');
    assert.ok(centre);
    await act('app-close'); await act('preferences', { uiLanguage: 'pl' });
    ok('menu Orbit z ikonami i tłumaczeniem, tytuł i wyśrodkowanie paneli');

    console.log(`features22: ${passed} OK`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
