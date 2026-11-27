require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `mem20-${Date.now()}`);
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
const heavy = n => `<title>Ciężka ${n}</title><body><h1>${n}</h1><input id=q><script>window.big=[];for(let i=0;i<30;i++)big.push(new Array(131072).fill(i+Math.random()));</script></body>`;
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end(heavy(q.url)); });
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9641 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9641'); return true; } catch { return false; } }, 'cdp', 45000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    for (let i = 1; i <= 3; i++) { if (i > 1) await act('new-tab'); await act('navigate', `${base}/p${i}`); await wait(async () => (await state()).tabs.some(t => t.url === `${base}/p${i}` && !t.loading), 'p' + i); }
    await delay(7000);
    const s = await state(); console.log(JSON.stringify(s.x20.memory));
    await act('memory-release'); await delay(6000);
    const s2 = await state(); console.log(JSON.stringify(s2.x20.memory), s2.tabs.map(t => [t.frozen, t.sleeping]).join(' '));
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
