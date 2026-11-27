require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `explore19-${Date.now()}`), shots = path.join(project, 'work', 'shots19');
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch {} await delay(80); } throw new Error('timeout: ' + label); }
function desk(name) { execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height;$g=[System.Drawing.Graphics]::FromImage($i);$g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size);$i.Save('${path.join(shots, name)}')`]); }
const html = `<title>Artykuł testowy</title><body style="font:16px Segoe UI;margin:0;background:#fff;color:#222"><header style="background:#0b5cad;color:#fff;padding:14px 40px">Nagłówek strony</header><main style="padding:20px 40px"><h1>Przykładowy artykuł</h1><p id="en">The quick brown fox jumps over the lazy dog. Browsers are complex pieces of software.</p><p>To jest tekst. <a href="#">Link</a></p><div style="display:flex;gap:16px"><div style="background:#f3f3f3;border:1px solid #ddd;padding:12px;width:300px">Ramka z tłem</div><div style="background:#fff3cd;border:1px solid #ffe08a;color:#7a5b00;padding:12px;width:300px">Ostrzeżenie żółte</div></div><div id="banner" style="position:fixed;bottom:0;left:0;right:0;background:#222;color:#fff;padding:16px 40px">Ta strona używa ciasteczek <button>OK</button></div><button>Przycisk</button><input placeholder="pole"></main></body>`;
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(html); });
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9597 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9597'); return true; } catch { return false; } }, 'cdp', 40000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl' }); await delay(400);
    await act('navigate', base + '/a'); await wait(async () => (await state()).tabs.some(t => t.url === base + '/a' && !t.loading), 'page');
    await act('new-tab'); await act('navigate', base + '/b'); await delay(800); await act('new-tab'); await act('navigate', 'https://example.com'); await delay(1500);
    const first = (await state()).tabs[0].id; await act('select-tab', first); await delay(800);
    const page = pages().find(p => p.url() === base + '/a');
    const modes = (process.argv[2] || 'all').split(',');
    const want = m => modes.includes('all') || modes.includes(m);
    if (want('dark')) { await act('page-dark'); await delay(1200); desk('d-dark.png'); await act('page-dark'); await delay(300); }
    if (want('freeze')) { await shell.evaluate(()=>{window.N=[];orbit.onNotice(t=>N.push(t));}); await act('select-tab', (await state()).tabs[1].id); await delay(500); console.log('before', JSON.stringify((await state()).tabs[0])); await act('freeze-tab', first); await delay(1500); console.log('after', JSON.stringify((await state()).tabs[0]), await shell.evaluate(()=>N)); await act('select-tab', first); await delay(2200); console.log('frozen', (await state()).tabs[0].frozen); desk('d-frozen.png'); await act('thaw-tab', first); await delay(2500); }
    if (want('tabs')) { await act('tab-search'); await delay(900); await pages().find(p => p.url().includes('/panels/')).keyboard.type('art'); await delay(500); desk('d-tabsearch.png'); await act('app-close'); }
    if (want('devkit')) { await act('devkit'); await delay(900); desk('d-devkit.png'); await act('app-close'); }
    if (want('fonts')) { await act('devkit-mode', 'fonts'); await delay(500); await page.mouse.move(400, 150); await delay(400); desk('d-fonts.png'); await page.keyboard.press('Escape'); }
    if (want('ruler')) { await act('devkit-mode', 'ruler'); await delay(500); await page.mouse.move(200, 120); await page.mouse.down(); await page.mouse.move(500, 300, { steps: 5 }); await delay(300); desk('d-ruler.png'); await page.mouse.up(); await page.keyboard.press('Escape'); }
    if (want('picker')) { await act('hide-element'); await delay(400); const b = await page.locator('#banner').boundingBox(); await page.mouse.move(b.x + 400, b.y + 20); await delay(300); desk('d-picker.png'); await page.mouse.click(b.x + 400, b.y + 20); await delay(600); console.log('banner hidden', await page.locator('#banner').isHidden()); desk('d-picked.png'); }
    if (want('translate')) { const b = await page.locator('#en').boundingBox(); await page.mouse.move(b.x + 2, b.y + 8); await page.mouse.down(); await page.mouse.move(b.x + 330, b.y + 8, { steps: 6 }); await page.mouse.up(); await delay(500); desk('d-trbtn.png'); }
    if (want('source')) { await act('view-source'); await delay(1500); desk('d-source.png'); await act('app-close'); }
    if (want('notes')) { await act('navigate', 'orbit://notes'); await delay(1200); await act('notes-save', { title: 'Lista zakupów', text: 'mleko\nchleb\nmasło' }); await act('notes-save', { title: '', text: 'Pomysł na weekend: wycieczka w góry, sprawdzić pogodę i zarezerwować nocleg', withPage: true }); await delay(800); desk('d-notes.png'); const p = pages().find(p => p.url().includes('/panels/')); await p.locator('.n19-card').first().click(); await delay(500); desk('d-note-edit.png'); await p.locator('#note-back').click(); await act('app-close'); }
    if (want('known')) { await act('known-open'); await delay(1500); desk('d-known.png'); await act('social-close'); }
    if (want('inspect')) { await act('devtools'); await delay(5000); desk('d-inspect.png'); await act('devtools-close'); }
    if (want('menu')) { await shell.locator('#address').click({ button: 'right' }); await delay(800); desk('d-addrmenu.png'); await act('app-close'); }
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
