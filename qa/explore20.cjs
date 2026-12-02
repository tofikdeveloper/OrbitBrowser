// Visual walk-through of the 0.20 screens: saves panel screenshots to work/shots20.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `explore20-${Date.now()}`), shots = path.join(project, 'work', 'shots20');
const importRoot = path.join(profile, 'import-root');
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panel = () => pages().find(p => p.url().includes('/panels/'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch {} await delay(80); } throw new Error('timeout: ' + label); }
const html = n => `<title>Strona ${n}</title><body style="font:16px Segoe UI;margin:0;background:#fff;color:#222"><header style="background:#0b5cad;color:#fff;padding:14px 40px">Nagłówek ${n}</header><main style="padding:20px 40px"><h1>Strona ${n}</h1><p>Tekst <a id="lnk" href="/link-target">link do innej strony</a> i obrazek:</p><img src="/img.svg" width="240" height="140"><form><input name="name" autocomplete="name" placeholder="Imię i nazwisko"><input name="email" type="email" autocomplete="email" placeholder="E-mail"></form></main></body>`;
const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="240" height="140"><rect width="240" height="140" fill="#f4a"/><circle cx="120" cy="70" r="40" fill="#fd0"/></svg>';
const server = http.createServer((q, r) => { if (q.url === '/img.svg') { r.setHeader('Content-Type', 'image/svg+xml'); return r.end(svg); } r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(html(q.url)); });
async function shot(name, target) { await (target || panel()).screenshot({ path: path.join(shots, `q-${name}.png`), fullPage: !target }); }
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true });
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ nativeFrame: false }));
    execFileSync('python', [path.join(__dirname, 'fixture20.py'), importRoot]);
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_IMPORT_ROOT: importRoot, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9598 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9598'); return true; } catch { return false; } }, 'cdp', 40000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl' }); await delay(400);
    await act('navigate', base + '/a'); await wait(async () => (await state()).tabs.some(t => t.url === base + '/a' && !t.loading), 'page');
    await act('new-tab'); await act('navigate', base + '/b'); await delay(1500);
    const modes = (process.argv[2] || 'all').split(','); const want = m => modes.includes('all') || modes.includes(m);
    const open = async (route, ms = 1600) => { await act('navigate', 'orbit://' + route); await delay(ms); };
    if (want('control')) { await delay(4000); await open('control', 2500); await shot('control'); await act('app-close'); }
    if (want('settings')) { await open('settings'); await shot('settings'); console.log('nav', await panel().evaluate(() => [...document.querySelectorAll('.sidebar nav > *')].map(n => (n.dataset.category || '#') + ':' + n.textContent.trim()).join(' | '))); for (const sec of ['memory20', 'appearance']) { await panel().evaluate(id => document.querySelector(`[data-category="${id}"]`)?.click(), sec); await delay(400); await shot('settings-' + sec); } await act('app-close'); }
    if (want('s21')) { for (const lang of ['pl', 'en']) { await act('preferences', { uiLanguage: lang }); await delay(400); await open('settings'); for (const sec of ['privacy', 'browsing']) { await panel().evaluate(id => (document.querySelector(`[data-category="${id}"]`) || document.querySelector(`[data-category*="${id}"]`))?.click(), sec); await delay(500); await shot(`s21-${sec}-${lang}`); console.log('ROW', await panel().evaluate(() => { const r = document.querySelector('#s21-custom-row'); return r && JSON.stringify({ hidden: r.hidden, disp: getComputedStyle(r).display, engine: document.querySelector('#search-engine').value }); })); } await act('app-close'); } await act('preferences', { uiLanguage: 'pl' }); await open('updates'); await shot('s21-updates'); await act('app-close'); }
    if (want('bar')) {
      await act('import-sources'); const src = (await state()).import.sources[0]; await act('import-scan', src.id); await act('import-run', { id: src.id, bookmarks: true, history: true, sessions: false, shortcuts: false }); await delay(1000);
      console.log('BAR', JSON.stringify((await shell.evaluate(() => [...document.querySelectorAll('#bm22 .bm22-item')].map(b => b.textContent)))));
      await shot('bar-shell', shell);
      await shell.click('#bm22 .bm22-item.folder'); await delay(1200); await shot('bar-folder'); console.log('FOLDER', JSON.stringify((await state()).appPanel));
      await act('app-close'); await delay(300);
      const box = await shell.locator('#bm22 .bm22-item.link').first().boundingBox(); await shell.mouse.click(box.x + 10, box.y + 8, { button: 'right' }); await delay(1200); await shot('bar-menu'); console.log('MENU', JSON.stringify((await state()).x22.ctx));
      await act('app-close'); await delay(300);
      await act('navigate', 'orbit://settings'); await delay(1800);
      await shell.click('#address'); await shell.keyboard.press('Control+A'); await shell.keyboard.type('kocham', { delay: 60 }); await delay(2500);
      await shot('bar-omni-settings', shell); const ov = pages().find(p => p.url().includes('/panels/omnibox')); console.log('OVERLAY', ov ? JSON.stringify(await ov.evaluate(() => ({ rows: document.querySelectorAll('.x18-omni-row').length, vis: document.visibilityState, w: innerWidth, h: innerHeight, page: document.body.dataset.page }))) : 'none'); if (ov) await ov.screenshot({ path: path.join(shots, 'q-bar-overlay.png') }); console.log('ROUTE', (await state()).appPanel?.route); if (process.env.SCREEN) { execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(project, 'work', 'screen.ps1'), path.join(shots, 'q-screen-omni.png')]); } console.log('OMNI', JSON.stringify((await state()).x18.omnibox.items.map(i => i.kind + ':' + i.title + (i.img ? '[img]' : ''))));
      await shell.keyboard.press('Escape'); await act('app-close');
      await open('import', 2000); await shot('import-22'); await act('app-close');
    }
    if (want('store')) {
      const url = 'https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh';
      await act('navigate', url); await delay(6000); { const c = pages().find(p => p.url().startsWith('https://consent.google.com')); if (c) { await c.getByRole('button', { name: /Odrzuć wszystko|Reject all/ }).first().click(); await delay(7000); } }
      console.log('TABS', JSON.stringify((await state()).tabs.map(t => [t.url, t.error])), pages().map(p => p.url()).join(' | ')); const pg = pages().find(p => p.url().startsWith('https://chromewebstore.google.com'));
      console.log('STOREBTN', JSON.stringify(await pg.evaluate(() => [...document.querySelectorAll('button')].filter(b => /chrome|orbit/i.test(b.textContent)).map(b => ({ t: b.textContent.trim(), d: b.disabled, o: b.dataset.orbit22 })))));
      console.log('DBG', JSON.stringify(await pg.evaluate(() => [window.__orbitStore22, location.pathname, typeof window.ipc, window.__orbitPage20 ? 'p20' : 'no20', window.__f22, document.readyState]))); await pg.screenshot({ path: path.join(shots, 'q-store.png') });
      const btn = pg.locator('button[data-orbit22]').first();
      if (await btn.count()) { await btn.click(); await delay(6000); const st = await state(); console.log('STORE', st.appPanel?.route, JSON.stringify({ busy: st.extensions.busy, error: st.extensions.error, preview: st.extensions.preview && st.extensions.preview.name })); await shot('store-preview'); }
    }
    if (want('ctx')) {
      await act('select-tab', (await state()).tabs[0].id); await delay(800);
      const pg = pages().find(p => p.url() === base + '/a');
      const shotScreen = n => execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(project, 'work', 'screen.ps1'), path.join(shots, `q-ctx-${n}.png`)]);
      execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(project, 'work', 'screen.ps1'), path.join(shots, 'q-ctx-x.png')]); require('fs').unlinkSync(path.join(shots, 'q-ctx-x.png'));
      const lb = await pg.locator('#lnk').boundingBox();
      for (const [name, x, y] of [['page', 700, 420]]) {
        await pg.mouse.click(x, y, { button: 'right' }); await delay(900);
        const out = path.join(shots, `q-ctx-${name}.png`);
        execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(project, 'work', 'screen-rect.ps1'), out]);
        await pg.mouse.click(1100, 700); await delay(500);
      }
    }
    if (want('look')) { await act('look', { enabled: true, accent: '#e0467c', base: '#2b2238', radius: 16, tabs: 'pill', address: 'floating', font: 'rounded', glass: true }); await delay(600); await shot('look-shell', shell); await act('look', { enabled: false }); }
    if (want('import')) {
      await open('import', 2000); await shot('import-1');
      const p = panel(); await p.evaluate(() => document.querySelector('.i20-source')?.click()); await delay(1500); await shot('import-2');
      await p.evaluate(() => document.querySelector('#i20-go')?.click()); await delay(2000); await shot('import-3');
      console.log('import', JSON.stringify((await state()).import.result));
      await act('app-close');
    }
    if (want('split')) {
      await act('split-picker'); await delay(1200); await shot('splitpick');
      const s = await state(); await act('split-pick', { id: s.tabs[0].id, side: 'right', vertical: true }); await delay(1500); await shot('split-v', shell);
      console.log('split', JSON.stringify((await state()).x20.split));
      await act('split-orientation', false); await delay(800); await shot('split-h', shell);
      await act('select-tab', (await state()).tabs[0].id); await act('new-tab'); await delay(600);
      console.log('split after other tab', JSON.stringify((await state()).x20.split));
    }
    if (want('peek')) { await act('peek-link', base + '/c'); await delay(2500); await shot('peek', shell); console.log('peek', JSON.stringify((await state()).x20.peek)); await act('peek-close'); }
    if (want('time')) { await act('time-limit', { host: '127.0.0.1', minutes: 30 }); await open('screen-time'); await shot('screen-time'); await act('app-close'); }
    if (want('autofill')) { await act('autofill-save', { label: 'Dom', name: 'Jan Kowalski', email: 'jan@example.com', city: 'Kraków' }); await open('autofill'); await shot('autofill'); await act('app-close'); }
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
