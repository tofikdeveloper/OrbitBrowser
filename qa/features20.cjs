// E2E checks for Orbit 0.20: link preview, autofill, site time limits, split view, look, memory, import.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features20-${Date.now()}`), importRoot = path.join(profile, 'import-root');
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panel = () => pages().find(p => p.url().includes('/panels/'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
const html = n => `<title>Strona ${n}</title><body style="font:16px Segoe UI;margin:30px"><h1>Strona ${n}</h1><p><a id="lnk" href="/target">link</a></p><form><input id="nm" name="name" autocomplete="name"><input id="em" name="email" type="email" autocomplete="email"><input id="pw" type="password"></form></body>`;
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(html(q.url)); });
const pageFor = url => wait(() => pages().find(p => p.url() === url), 'page ' + url);
let passed = 0; const ok = (name) => { passed++; console.log('  ✓', name); };
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    execFileSync('python', [path.join(__dirname, 'fixture20.py'), importRoot]);
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_IMPORT_ROOT: importRoot, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9662 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9662'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl' });
    await act('navigate', base + '/a'); await wait(async () => (await state()).tabs.some(t => t.url === base + '/a' && !t.loading), 'page a');
    const a = await pageFor(base + '/a');

    // 42: link preview with Shift+click
    await a.click('#lnk', { modifiers: ['Shift'] });
    const peek = await wait(async () => (await state()).x20.peek, 'peek');
    assert.ok(peek.url.endsWith('/target')); assert.equal((await state()).appPanel?.route, 'peek');
    assert.equal((await state()).tabs.length, 1, 'peek must not open a tab');
    ok('Shift+klik otwiera podgląd linku');
    await act('peek-open-background');
    await wait(async () => (await state()).tabs.length === 2 && !(await state()).x20.peek, 'peek → background tab');
    { const st = await state(); assert.equal(st.tabs.find(t => t.id === st.activeId).url, base + '/a'); }
    ok('„Otwórz w tle” tworzy kartę w tle i zamyka podgląd');

    // 50: autofill only after the user picks a profile in the Orbit popup
    await act('autofill-save', { label: 'Dom', name: 'Jan Kowalski', email: 'jan@example.com' });
    assert.equal((await state()).x20.autofillCount, 1);
    const stored = await fs.readFile(path.join(profile, 'autofill.dat')).catch(() => Buffer.alloc(0));
    assert.ok(stored.length > 0 && !stored.includes('Kowalski'), 'profiles are encrypted at rest');
    ok('profil zapisany i zaszyfrowany (DPAPI)');
    await wait(async () => (await a.evaluate(() => typeof window.__orbitPage20?.fill)) === 'function', 'page20 loaded');
    await a.click('#nm');
    await a.evaluate(() => window.ipc.postMessage(JSON.stringify({ type: 'page20-autofill', value: { x: 30, bottom: 120 } })));
    await wait(async () => (await state()).appPanel?.route === 'autofill-pick' && panel()?.url().includes('autofill-pick'), 'autofill popup');
    assert.equal(await a.$eval('#nm', e => e.value), '', 'nothing filled before the pick');
    const pick = await wait(async () => (await panel().$('.af20-pick')) && panel(), 'pick list');
    await pick.click('.af20-pick');
    await wait(async () => (await a.$eval('#nm', e => e.value)) === 'Jan Kowalski', 'name filled');
    assert.equal(await a.$eval('#em', e => e.value), 'jan@example.com');
    assert.equal(await a.$eval('#pw', e => e.value), '', 'password untouched');
    ok('autouzupełnianie wypełnia pola dopiero po wyborze w okienku Orbit');

    // 45: time limits
    await act('time-limit', { host: '127.0.0.1', minutes: 20 });
    assert.equal((await state()).x20.time.activeLimit, 20);
    await act('time-limit', { host: 'javascript:alert(1)', minutes: 5 });
    assert.ok(!Object.keys((await act('state')).x20.time).includes('javascript'));
    await act('navigate', 'orbit://screen-time'); await wait(() => panel()?.$('#st20-limits .st20-limit'), 'limits list');
    ok('dzienny limit zapisany i widoczny w panelu czasu');
    await act('app-close');

    // split: persistent pair, vertical layout, close one side
    const s0 = await state();
    await act('split-picker'); await delay(400);
    await act('split-pick', { id: s0.tabs[1].id, side: 'right', vertical: true });
    let sp = (await state()).x20.split;
    assert.ok(sp.shown && sp.vertical);
    await act('new-tab'); await delay(300);
    assert.equal((await state()).x20.split.shown, null, 'split hidden on another tab');
    await act('select-tab', s0.tabs[0].id); await delay(300);
    assert.ok((await state()).x20.split.shown, 'split back when returning');
    await act('split-close-side', 1);
    assert.equal((await state()).x20.split.pair, null);
    ok('podzielony widok: pionowy układ, zapamiętanie, zamykanie strony');

    // look
    await act('look', { enabled: true, accent: '#e0467c', tabs: 'pill', radius: 40, font: 'evil' });
    const look = (await state()).x20.look;
    assert.equal(look.radius, 18); assert.equal(look.font, 'system');
    await wait(async () => shell.evaluate(() => document.documentElement.dataset.lookTabs === 'pill'), 'shell look');
    await act('look', { enabled: false });
    ok('własny wygląd stosowany w powłoce i walidowany');

    // memory: release + force freeze
    const st2 = await state(); const bg = st2.tabs.find(t => t.id !== st2.activeId && t.url.startsWith('http'));
    await act('freeze-tab-force', bg.id);
    await wait(async () => (await state()).tabs.find(t => t.id === bg.id)?.frozen, 'force freeze', 20000);
    ok('wymuszone zamrożenie karty zwalnia jej widok');
    await act('memory-release');
    await wait(async () => (await state()).x20.memory.released, 'release result', 20000);
    ok('„Zwolnij pamięć” zwraca wynik');

    // import
    await act('import-sources');
    const src = (await state()).import.sources.find(x => x.profile === 'Prywatny');
    assert.ok(src && src.id === 'Chrome/Profile 1', 'real profile names + stable ids');
    await act('import-scan', src.id);
    assert.equal((await state()).import.scan.bookmarks, 2);
    await act('import-run', { id: src.id, bookmarks: true, history: false, sessions: false, shortcuts: false });
    const r = (await state()).import.result;
    assert.equal(r.bookmarks, 2); assert.equal(r.history, 0, 'history unchecked → not imported');
    ok('import: nazwy profili, skan, respektowanie wyboru');

    console.log(`features20: ${passed} OK`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
