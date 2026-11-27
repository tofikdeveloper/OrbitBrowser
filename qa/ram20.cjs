// RAM probe: opens heavy tabs, then measures the engine before/after sleeping, freezing and idle.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `ram20-${Date.now()}`);
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
// ~60 MB of JS heap + a big DOM per tab
const heavy = n => `<title>Ciężka ${n}</title><body><h1>Strona ${n}</h1><script>window.big=[];for(let i=0;i<60;i++)big.push(new Array(131072).fill(i+Math.random()));const f=document.createDocumentFragment();for(let i=0;i<8000;i++){const d=document.createElement('div');d.textContent='Wiersz '+i;f.append(d);}document.body.append(f);</script></body>`;
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(heavy(q.url)); });
async function sample(label) { await delay(4500); const s = (await state()).resources.sample; console.log(label.padEnd(28), 'private', s.privateMiB.toFixed(0).padStart(5), 'MiB  working', s.workingSetMiB.toFixed(0).padStart(5), 'MiB  procs', s.processCount); return s; }
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(process.env.ORBIT_RUST_EXE || path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9631 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9631'); return true; } catch { return false; } }, 'cdp', 45000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    await sample('start');
    for (let i = 1; i <= 6; i++) { if (i > 1) await act('new-tab'); await act('navigate', `${base}/p${i}`); await wait(async () => (await state()).tabs.some(t => t.url === `${base}/p${i}` && !t.loading), 'p' + i); }
    await sample('6 heavy tabs');
    const ids = (await state()).tabs.map(t => t.id);
    for (const id of ids.slice(0, 5)) await act('freeze-tab', id);
    await wait(async () => (await state()).tabs.filter(t => t.frozen).length === 5, 'frozen', 30000);
    await sample('5 frozen');
    await act('preferences', { ramBudgetEnabled: true, ramBudgetMiB: 1024 });
    await sample('limit 1024');
    console.log(JSON.stringify((await state()).resources.ram));
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
