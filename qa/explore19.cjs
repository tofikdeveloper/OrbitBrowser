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
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(`<title>Artykuł</title><body style="font:16px Segoe UI;margin:40px;background:#fff;color:#222"><header style="background:#0b5cad;color:#fff;padding:14px">Nagłówek strony</header><h1>Przykładowy artykuł</h1><p>To jest tekst. <a href="#">Link</a></p><img src="https://picsum.photos/400/200" width=400 height=200 style="background:#c33"><div style="background:#f3f3f3;border:1px solid #ddd;padding:12px">Ramka z tłem</div><button>Przycisk</button><input placeholder="pole"></body>`); });
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9596 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9596'); return true; } catch { return false; } }, 'cdp', 40000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl' }); await delay(500);
    await act('navigate', base + '/a'); await wait(async () => (await state()).tabs.some(t => t.url === base + '/a' && !t.loading), 'page');
    await delay(1500);
    const mode = process.argv[2] || 'all';
    if (mode === 'all' || mode === 'dark') { await act('page-dark'); await delay(800); desk('dark.png'); await act('page-dark'); }
    if (mode === 'all' || mode === 'freeze') { const id = (await state()).activeId; await act('new-tab'); await delay(500); await act('freeze-tab', id); await delay(1200); await act('select-tab', id); await delay(2000); desk('frozen.png'); await act('thaw-tab', id); await delay(2000); }
    if (mode === 'freeze2') { await shell.evaluate(()=>{window.N=[];orbit.onNotice(t=>N.push(t));}); const id=(await state()).activeId; await act('freeze-tab', id); await delay(2500); let t=(await state()).tabs.find(t=>t.id===id); console.log('active freeze', JSON.stringify(t), await shell.evaluate(()=>N)); desk('frozen-active.png'); await act('thaw-tab', id); await delay(2500); await act('new-tab'); await delay(800); await act('freeze-tab', id); await delay(2500); t=(await state()).tabs.find(t=>t.id===id); console.log('bg freeze', JSON.stringify(t), await shell.evaluate(()=>N)); }
    if (mode === 'all' || mode === 'inspect') { await act('devtools'); await delay(5000); desk('inspect.png'); await act('devtools-close'); await delay(500); }
    if (mode === 'all' || mode === 'notes') { await act('navigate', 'orbit://notes'); await delay(1500); await act('notes-save', { text: 'Lista zakupów\nmleko\nchleb' }); await act('notes-save', { text: '', withPage: true }); await delay(800); desk('notes.png'); await act('app-close'); }
    if (mode === 'all' || mode === 'known') { await act('known-open'); await delay(1500); desk('known.png'); }
    console.log(JSON.stringify((await state()).tools?.inspector));
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
