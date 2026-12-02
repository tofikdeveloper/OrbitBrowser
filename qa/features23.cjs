// E2E checks for Orbit 0.23: real element full screen and F11, hard reload,
// back/forward history list, bookmark all tabs + export, tab moving, new
// settings and the Orbit Inspector (DOM tree, console, network) — fixtures only.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features23-${Date.now()}`), downloads = path.join(profile, 'downloads');
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panel = () => pages().find(p => p.url().includes('/panels/') && !p.url().includes('/panels/omnibox') && !p.url().includes('/panels/inspector'));
const inspector = () => pages().find(p => p.url().includes('/panels/inspector'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
let lastHeaders = {};
const server = http.createServer((q, r) => {
  if (q.url.startsWith('/hard')) lastHeaders = q.headers;
  r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.setHeader('Cache-Control', 'max-age=600');
  r.end(`<title>Strona ${q.url}</title><h1 id="head">Strona ${q.url}</h1><button id="fs" onclick="document.getElementById('box').requestFullscreen()">pełny</button><button id="notify" onclick="Notification.requestPermission().then(r=>document.title='perm:'+r)">n</button><button id="geo" onclick="navigator.geolocation.getCurrentPosition(()=>document.title='geo:ok',e=>document.title='geo:'+e.code)">g</button><div id="box" style="width:200px;height:120px;background:#345"><p class="inner">wideo</p></div><script>console.log('hello23', {a:1});console.warn('uwaga23')</script>`);
});
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const loaded = url => wait(async () => (await state()).tabs.some(t => t.url === url && !t.loading), 'load ' + url);
const tabPage = url => wait(() => pages().find(p => p.url() === url), 'page ' + url);
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    const local = path.join(profile, 'lokalny plik.html'), picked = path.join(profile, 'wybrany.html');
    await fs.writeFile(local, '<title>Plik lokalny</title><h1>z dysku</h1>'); await fs.writeFile(picked, '<title>Wybrany plik</title>');
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_DOWNLOAD_DIR: downloads, ORBIT_TEST_OPEN_FILE: picked, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9665 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9665'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl', searchSuggest: false, nativeFrame: false }); // this suite checks the web popups
    assert.match((await state()).versions.orbit, /^0\.(2[3-9])\.\d+$/);

    // element full screen (like a YouTube video) fills the whole screen
    await act('navigate', base + '/a'); await loaded(base + '/a');
    const pa = await tabPage(base + '/a');
    const before = await pa.evaluate(() => [innerWidth, innerHeight]);
    await pa.click('#fs');
    await wait(async () => (await state()).x23.videoFullscreen, 'video fullscreen');
    await wait(async () => { const [w, h, sw, sh] = await pa.evaluate(() => [innerWidth, innerHeight, screen.width, screen.height]); return Math.abs(w - sw) <= 2 && Math.abs(h - sh) <= 2; }, 'page covers the screen');
    assert.equal(await pa.evaluate(() => document.fullscreenElement?.id), 'box');
    ok('pełny ekran elementu (wideo) zajmuje cały ekran');
    await act('stop-esc'); // what the native Esc accelerator sends
    await wait(async () => !(await state()).x23.fullscreen, 'left video fullscreen');
    await wait(async () => { const [w, h] = await pa.evaluate(() => [innerWidth, innerHeight]); return Math.abs(w - before[0]) <= 2 && Math.abs(h - before[1]) <= 2; }, 'page size restored');
    ok('Esc zamyka pełny ekran wideo i przywraca okno');

    // F11: only the page is visible
    await act('fullscreen');
    await wait(async () => (await state()).x23.f11, 'f11');
    await wait(async () => { const [w, h, sw, sh] = await pa.evaluate(() => [innerWidth, innerHeight, screen.width, screen.height]); return Math.abs(w - sw) <= 2 && Math.abs(h - sh) <= 2; }, 'f11 page covers screen');
    ok('F11 ukrywa cały interfejs, widać tylko stronę');
    await act('fullscreen');
    await wait(async () => !(await state()).x23.f11, 'f11 off');
    await wait(async () => { const [w] = await pa.evaluate(() => [innerWidth]); return Math.abs(w - before[0]) <= 2; }, 'f11 restored');
    ok('ponowne F11 przywraca okno z paskami');

    // a maximized window must not leave the page shifted in full screen
    await act('maximize'); await wait(async () => (await state()).maximized, 'maximized');
    await pa.click('#fs');
    await wait(async () => { const [w, h, sw, sh] = await pa.evaluate(() => [innerWidth, innerHeight, screen.width, screen.height]); return Math.abs(w - sw) <= 2 && Math.abs(h - sh) <= 2; }, 'maximized fullscreen covers screen');
    await act('stop-esc');
    await wait(async () => (await state()).maximized && !(await state()).x23.fullscreen, 'maximized again');
    await act('fullscreen');
    await wait(async () => { const [w, h, sw, sh] = await pa.evaluate(() => [innerWidth, innerHeight, screen.width, screen.height]); return Math.abs(w - sw) <= 2 && Math.abs(h - sh) <= 2; }, 'maximized f11 covers screen');
    await act('fullscreen');
    await wait(async () => (await state()).maximized && !(await state()).x23.f11, 'maximized after f11');
    await act('maximize');
    ok('pełny ekran i F11 działają też w zmaksymalizowanym oknie');

    // local files: typed path, file:// and Ctrl+O
    await act('navigate', local);
    await wait(async () => { const s = await state(); const t = s.tabs.find(t => t.id === s.activeId); return t.url.startsWith('file:///') && t.title === 'Plik lokalny'; }, 'local file');
    await act('open-file');
    await wait(async () => (await state()).tabs.some(t => t.url.startsWith('file:///') && t.title === 'Wybrany plik'), 'picked file');
    ok('otwieranie plików z dysku (ścieżka, file://, Ctrl+O)');

    // site permissions are asked, not silently denied
    await act('navigate', base + '/perm'); await loaded(base + '/perm');
    const pp = await tabPage(base + '/perm');
    await pp.click('#notify');
    await wait(async () => (await state()).appPanel?.route === 'permission23', 'permission prompt');
    assert.equal((await state()).x23.permission.kind, 'notifications');
    const prompt = await wait(() => panel(), 'prompt panel');
    await wait(() => prompt.$('.p23-deny'), 'prompt buttons');
    assert.ok((await prompt.$eval('.p23-head', e => e.textContent)).includes('127.0.0.1'));
    await prompt.click('.p23-deny');
    await wait(async () => (await pp.title()) === 'perm:denied', 'denied');
    assert.notEqual((await state()).appPanel?.route, 'permission23');
    await pp.click('#geo');
    await wait(async () => (await state()).x23.permission?.kind === 'geolocation', 'geo prompt');
    await act('perm23-answer', { req: (await state()).x23.permission.req, state: 'ask' });
    await wait(async () => (await pp.title()) === 'geo:1', 'geo not granted');
    ok('strona pyta o uprawnienia (powiadomienia, lokalizacja) i zapamiętuje odmowę');

    // picture in picture without a video
    await act('pip23');
    await wait(async () => (await state()).x23.pip === 'none', 'pip none');
    ok('obraz w obrazie zgłasza brak filmu');

    // hard reload bypasses the cache
    await act('navigate', base + '/hard'); await loaded(base + '/hard');
    lastHeaders = {};
    await act('reload-hard');
    await wait(() => lastHeaders['cache-control'] === 'no-cache' || lastHeaders.pragma === 'no-cache', 'no-cache request');
    ok('Ctrl+Shift+R odświeża bez pamięci podręcznej');

    // back / forward history list
    await act('navigate', base + '/b'); await loaded(base + '/b');
    await act('navigate', base + '/c'); await loaded(base + '/c');
    const rect = await shell.$eval('#back', b => { const r = b.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; });
    await act('nav23', { dir: 'back', rect });
    await wait(async () => (await state()).appPanel?.route === 'nav-history', 'nav popup');
    const nav = (await state()).x23.nav;
    assert.deepEqual(nav.items.slice(0, 3).map(i => i.url), [base + '/b', base + '/hard', base + '/perm']);
    const np = await wait(() => panel(), 'nav panel');
    await wait(async () => (await np.$$('#page-nav-history .bm22-row')).length >= 3, 'nav rows');
    await np.click('#page-nav-history .bm22-row >> nth=2');
    await wait(async () => { const s = await state(); return s.tabs.find(t => t.id === s.activeId).url === base + '/perm'; }, 'went back to perm');
    ok('prawy klik na Wstecz pokazuje historię karty i przechodzi do wpisu');
    await shell.click('#forward', { button: 'right' });
    await wait(async () => (await state()).appPanel?.route === 'nav-history' && (await state()).x23.nav.dir === 'forward', 'forward list');
    assert.equal((await state()).x23.nav.items[0].url, base + '/hard');
    await act('app-close');
    ok('prawy klik na Dalej pokazuje strony do przodu');

    // bookmark all tabs + export
    await act('new-tab-url', base + '/d'); await loaded(base + '/d');
    await act('bookmark-all');
    const saved = (await state()).bookmarks.filter(b => /^Pasek zakładek\/Zapisane karty/.test(b.folder || ''));
    assert.ok(saved.length >= 2 && saved.some(b => b.url === base + '/d'));
    ok('Ctrl+Shift+D zapisuje wszystkie karty w folderze na pasku');
    await act('bookmarks-export');
    const html = await wait(async () => fs.readFile(path.join(downloads, 'Orbit-bookmarks.html'), 'utf8'), 'export file');
    assert.match(html, /NETSCAPE-Bookmark-file-1/); assert.ok(html.includes(base + '/d')); assert.match(html, /<H3>Zapisane karty/);
    ok('eksport zakładek do HTML (format Netscape)');

    // moving tabs
    const order = s => s.tabs.map(t => t.id);
    const s1 = await state(); const active = s1.activeId, idx = order(s1).indexOf(active);
    await act('tab-move-left');
    assert.equal(order(await state()).indexOf(active), idx - 1);
    await act('tab-move-right');
    assert.equal(order(await state()).indexOf(active), idx);
    ok('Ctrl+Shift+PgUp/PgDn przesuwa kartę');

    // settings: startup + ask where to save
    await act('preferences', { startup: 'restore', askDownload: true });
    let p = (await state()).preferences; assert.equal(p.startup, 'restore'); assert.equal(p.askDownload, true);
    await act('preferences', { startup: 'bogus', askDownload: false });
    p = (await state()).preferences; assert.equal(p.startup, 'restore'); assert.equal(p.askDownload, false);
    await act('navigate', 'orbit://settings');
    const sp = await wait(() => pages().find(x => x.url().includes('/pages/settings') || x.url().includes('/panels/settings')), 'settings page');
    await wait(() => sp.$('#s23-startup'), 'startup row');
    assert.equal(await sp.$eval('#s23-startup', e => e.value), 'restore');
    assert.equal(await sp.$eval('#s23-ask', e => e.getAttribute('aria-checked')), 'false');
    await act('preferences', { startup: 'ask' });
    ok('ustawienia: start przeglądarki i pytanie o miejsce zapisu');

    // new window: a second Orbit window of the same profile
    const shells = () => pages().filter(p => p.url().startsWith('https://orbit.shell/index.html'));
    await act('new-window', base + '/w2');
    const second = await wait(() => shells().find(p => p !== shell), 'second window', 45000);
    const act2 = (t, v) => second.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
    await wait(async () => { const s = await act2('state'); return s.ready && s.x23.secondary && s.tabs.some(t => t.url === base + '/w2'); }, 'second window tab');
    assert.equal((await state()).x23.secondary, false);
    await act2('bm22-add-link', { url: base + '/z-drugiego-okna' });
    await wait(async () => (await state()).bookmarks.some(b => b.url === base + '/z-drugiego-okna'), 'bookmark synced to main window');
    await act('preferences', { showBookmarks: false });
    await wait(async () => (await act2('state')).preferences.showBookmarks === false, 'prefs synced to second window');
    await act('preferences', { showBookmarks: true });
    await act2('close').catch(() => {});
    await wait(() => shells().length === 1, 'second window closed');
    ok('Ctrl+N otwiera nowe okno, które dzieli zakładki i ustawienia z głównym');
    await act('new-tab-url', base + '/move'); await loaded(base + '/move');
    const moving = (await state()).activeId;
    await act('tab-command', { id: moving, command: 'window' });
    const third = await wait(() => shells().find(p => p !== shell), 'moved window', 45000);
    await wait(async () => (await third.evaluate(() => orbit.action('state'))).tabs.some(t => t.url === base + '/move'), 'moved tab');
    assert.ok(!(await state()).tabs.some(t => t.id === moving));
    await third.evaluate(() => orbit.action('close')).catch(() => {});
    await wait(() => shells().length === 1, 'moved window closed');
    ok('karta przeniesiona do nowego okna');

    // Orbit Inspector
    await act('select-tab', (await state()).tabs.find(t => t.url === base + '/d').id); await loaded(base + '/d');
    await act('devtools');
    await wait(async () => (await state()).x23.inspector, 'inspector open');
    const ip = await wait(() => inspector(), 'inspector page');
    const logs = []; ip.on('console', m => logs.push(m.type() + ': ' + m.text())); ip.on('pageerror', e => logs.push('pageerror: ' + e.message));
    try { await wait(async () => (await ip.$$('#tree .row')).length > 3, 'dom tree'); }
    catch (e) { console.log(JSON.stringify(await ip.evaluate(() => ({ empty: document.querySelector('#empty').hidden, tree: document.querySelector('#tree').innerHTML.slice(0, 300), url: location.href }))), logs); throw e; }
    const tree = await ip.$eval('#tree', e => e.textContent);
    assert.ok(tree.includes('body') && tree.includes('h1'), tree.slice(0, 200));
    assert.equal(await ip.$eval('html', e => e.dataset.theme === 'dark' || e.dataset.theme === 'light'), true);
    const box = await ip.evaluate(() => { const r = document.body.getBoundingClientRect(); return r.width; });
    assert.ok(box > 200);
    assert.equal((await state()).tools.inspector.open, true);
    ok('Inspektor Orbit otwiera się w panelu z drzewem DOM');
    // select h1 and read styles
    await ip.evaluate(() => { const r = [...document.querySelectorAll('#tree .row')].find(x => x.textContent.startsWith('<h1')); r.click(); });
    await wait(async () => (await ip.$eval('#side-body', e => e.textContent)).includes('element.style'), 'styles');
    await ip.click('[data-side="computed"]');
    await wait(async () => (await ip.$eval('#side-body', e => e.textContent)).includes('font-size'), 'computed');
    const shot = async n => { if (process.env.SHOTS23) await ip.screenshot({ path: path.join(project, 'work', 'shots20', `inspector-${n}.png`) }); };
    await ip.click('[data-side="styles"]'); await delay(400); await shot('elements');
    ok('wybrany element pokazuje style i obliczone właściwości');
    // console: page messages and evaluation
    await ip.click('[data-pane="console"]');
    await wait(async () => (await ip.$eval('#console-out', e => e.textContent)).includes('hello23'), 'console log');
    assert.ok(await ip.$eval('#console-out', e => e.textContent.includes('uwaga23')));
    assert.equal(await ip.$eval('#badge-warn', e => e.hidden), false);
    await ip.fill('#console-in', 'document.title + " / " + (6*7)');
    await ip.press('#console-in', 'Enter');
    await wait(async () => (await ip.$eval('#console-out', e => e.textContent)).includes('Strona /d / 42'), 'evaluate');
    await shot('console');
    ok('konsola pokazuje logi strony i wykonuje JavaScript');
    // network
    await ip.click('[data-pane="network"]');
    await ip.click('#net-reload');
    await wait(async () => (await ip.$$('#net-rows .net-row')).length >= 1, 'network rows');
    await wait(async () => (await ip.$$eval('#net-rows .net-row .nm', r => r.map(x => x.textContent))).includes('d'), 'document row');
    assert.ok(!(await ip.$eval('#net-status', e => e.textContent)).includes(' -'));
    await ip.click('#net-rows .net-row');
    await wait(async () => (await ip.$eval('#net-detail-body', e => e.textContent)).includes('200'), 'net detail');
    await shot('network');
    ok('zakładka Sieć nagrywa żądania i pokazuje szczegóły');
    // application
    await (await tabPage(base + '/d')).evaluate(() => localStorage.setItem('orbit23', 'wartość'));
    await ip.click('[data-pane="application"]');
    await wait(async () => (await ip.$eval('#app-table', e => e.textContent)).includes('orbit23'), 'local storage');
    await shot('application'); await ip.click('[data-pane="performance"]'); await delay(2500); await shot('performance');
    ok('zakładka Aplikacja pokazuje Local Storage');
    // language follows the browser
    await act('preferences', { uiLanguage: 'en' });
    await wait(async () => (await ip.$eval('[data-pane="console"]', e => e.textContent)).startsWith('Console'), 'english inspector');
    assert.equal(await ip.$eval('[data-pane="network"]', e => e.textContent), 'Network');
    await act('preferences', { uiLanguage: 'pl' });
    await wait(async () => (await ip.$eval('[data-pane="console"]', e => e.textContent)).startsWith('Konsola'), 'polish inspector');
    ok('inspektor jest przetłumaczony i zmienia język razem z przeglądarką');
    // picker and close
    await act('inspect-element');
    await wait(async () => (await ip.$eval('#pick', e => e.getAttribute('aria-pressed'))) === 'true', 'picker on');
    await ip.click('#pick');
    await act('devtools-close');
    await wait(async () => !(await state()).x23.inspector && !(await state()).tools.inspector.open, 'inspector closed');
    ok('wybieranie elementu i zamykanie inspektora');

    await fs.writeFile(path.join(project, 'work/features23-tests.json'), JSON.stringify({ version: (await state()).versions.orbit, passed }, null, 2));
    console.log(`features23: ${passed} checks passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { server.close(); if (browser) await browser.close().catch(() => {}); if (app) app.kill(); }
})();
