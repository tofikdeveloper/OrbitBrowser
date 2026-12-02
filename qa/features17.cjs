require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert/strict');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features17-${Date.now()}`), shots = path.join(project, 'work', 'shots17'), passed = [];
let app, browser, shell, base;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v, p = shell) => p.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const ok = text => { passed.push(text); console.log('✓', text); };
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch (e) { if (!/context was destroyed|Target closed/i.test(e.message)) throw e; } await delay(50); } throw new Error('timeout: ' + label); }
const article = '<!doctype html><title>Artykuł testowy</title><style>body{font:16px sans-serif}</style><nav>menu menu menu</nav><article><h1>Artykuł testowy</h1>' + Array.from({ length: 8 }, (_, i) => `<p>Akapit ${i} — Orbit szuka słowa kometa w tekście. Kometa leci szybko, a kometa świeci jasno przez całą noc nad miastem.</p>`).join('') + '</article><aside class="sidebar">Reklama</aside>';
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(q.url.startsWith('/article') ? article : `<title>Strona ${q.url}</title><h1>Strona ${q.url}</h1>`); });
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); base = `http://127.0.0.1:${server.address().port}`;
    await fs.writeFile(path.join(profile, 'history.json'), JSON.stringify([
      { id: 'a', url: base.replace('127.0.0.1', 'localhost') + '/article', title: 'Lokalny artykuł', visitedAt: Date.now() },
      { id: 'b', url: 'https://github.com/rust-lang/rust', title: 'rust-lang/rust', visitedAt: Date.now() - 1000 },
      { id: 'c', url: 'https://github.com/', title: 'GitHub', visitedAt: Date.now() - 2000 }]));
    app = spawn(process.env.ORBIT_RUST_EXE || path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9594 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9594'); return true; } catch { return false; } }, 'cdp');
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { nativeFrame: false }); // this suite checks the web menus, which stay when the native frame is off
    await shell.screenshot({ path: path.join(shots, 'newtab.png') });

    const visible = await shell.evaluate(() => ['#bookmarks-hint', '.search-caption', '.address-shortcut', '.bookmarks-bar .version'].map(s => { const e = document.querySelector(s); return e && getComputedStyle(e).display !== 'none' && e.textContent.trim(); }).filter(Boolean));
    assert.deepEqual(visible, []); ok('usunięto zbędne podpisy z nowej karty i paska zakładek');

    // address bar completion
    await shell.locator('#address').click();
    await shell.keyboard.type('gith', { delay: 40 });
    await wait(async () => (await shell.locator('#address').inputValue()) === 'github.com/', 'completion');
    const sel = await shell.evaluate(() => { const i = document.querySelector('#address'); return [i.selectionStart, i.selectionEnd, document.querySelector('#address-hint').textContent]; });
    assert.deepEqual(sel, [4, 11, '— GitHub']); ok('pasek adresu uzupełnia domenę z historii i pokazuje tytuł');
    await shell.screenshot({ path: path.join(shots, 'autocomplete.png') });
    await shell.keyboard.press('Backspace');
    assert.equal(await shell.locator('#address').inputValue(), 'gith'); ok('Backspace usuwa podpowiedź');
    await shell.keyboard.press('Escape');

    // find in page
    await act('navigate', base + '/article');
    await wait(async () => (await state()).tabs.some(t => t.url === base + '/article' && !t.loading), 'article');
    const page = await (async () => { let p; await wait(() => (p = pages().find(x => x.url() === base + '/article')), 'page'); return p; })();
    await act('find');
    await wait(() => page.evaluate(() => Boolean(document.querySelector('orbit-find'))), 'find bar');
    await page.keyboard.type('kometa', { delay: 20 });
    await wait(() => page.evaluate(() => CSS.highlights.get('orbit-find')?.size === 24), 'highlights');
    await page.keyboard.press('Enter');
    await page.screenshot({ path: path.join(shots, 'find.png') });
    ok('Ctrl+F: pasek wyszukiwania znajduje i podświetla 24 trafienia');
    await page.keyboard.press('Escape');
    await wait(() => page.evaluate(() => !document.querySelector('orbit-find') && !CSS.highlights.has('orbit-find')), 'find closed');
    ok('Esc zamyka wyszukiwanie i czyści podświetlenia');

    // reader
    await act('reader');
    await wait(() => page.evaluate(() => Boolean(document.querySelector('orbit-reader'))), 'reader');
    await delay(300);
    await page.screenshot({ path: path.join(shots, 'reader.png') });
    ok('tryb czytania otwiera widok artykułu');
    await act('reader');
    await wait(() => page.evaluate(() => !document.querySelector('orbit-reader')), 'reader closed');

    // reopen closed tab
    await act('new-tab-url', base + '/drugi');
    await wait(async () => (await state()).tabs.length === 2, 'two tabs');
    await act('close-active');
    await wait(async () => (await state()).tabs.length === 1, 'closed');
    await act('reopen-tab');
    await wait(async () => (await state()).tabs.some(t => t.url === base + '/drugi'), 'reopened');
    ok('Ctrl+Shift+T przywraca zamkniętą kartę');
    await act('select-tab-index', 1);
    await wait(async () => { const s = await state(); return s.activeId === s.tabs[0].id; }, 'tab 1');
    ok('Ctrl+1..9 przełącza karty');

    // menu
    await act('menu');
    await wait(async () => (await state()).appPanel?.route === 'menu' && (await state()).appPanel.ready, 'menu');
    const menu = pages().find(p => p.url().includes('/panels/'));
    const rows = await menu.evaluate(() => [...document.querySelectorAll('[data-orbit17]')].map(b => b.dataset.orbit17));
    assert.deepEqual(rows, ['reopen-tab', 'find', 'reader', 'copy-url', 'navigate']);
    await menu.screenshot({ path: path.join(shots, 'menu.png') });
    ok('menu Orbit ma nowe pozycje');
    await act('app-close');

    await delay(300);
    await act('navigate', 'orbit://history');
    try { await wait(async () => (await state()).appPanel?.route === 'history' && (await state()).appPanel.ready, 'history'); }
    catch (e) { console.error('appPanel', JSON.stringify((await state()).appPanel), pages().map(p => p.url())); const pp = pages().find(p => p.url().includes('/panels/')); if (pp) console.error(await pp.evaluate(() => [document.body.className, location.href])); throw e; }
    await delay(400);
    await pages().find(p => p.url().includes('/panels/')).screenshot({ path: path.join(shots, 'history.png') });
    await act('app-close');
    console.log('PASSED', passed.length);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
