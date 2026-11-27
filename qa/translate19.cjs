// Manual check of the selection-translate bubble against the real Google endpoint (needs internet).
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `translate19-${Date.now()}`);
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch {} await delay(100); } throw new Error('timeout: ' + label); }
const server = http.createServer((q, r) => { r.setHeader('Content-Type', 'text/html;charset=utf-8'); r.end('<title>T</title><body style="font:20px Segoe UI;padding:40px"><p id="en">The quick brown fox jumps over the lazy dog.</p></body>'); });
function walk(node, fn) { fn(node); for (const k of ['children', 'shadowRoots']) for (const c of node[k] || []) walk(c, fn); if (node.contentDocument) walk(node.contentDocument, fn); }
async function find(cdp, test) { const { root } = await cdp.send('DOM.getDocument', { depth: -1, pierce: true }); let hit = null; walk(root, n => { if (!hit && test(n)) hit = n; }); return hit; }
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const url = `http://127.0.0.1:${server.address().port}/`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9621 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9621'); return true; } catch { return false; } }, 'cdp', 45000);
    await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))), 'shell');
    await wait(async () => (await act('state')).ready, 'ready');
    await act('preferences', { uiLanguage: 'pl' });
    await act('navigate', url); await wait(() => pages().some(p => p.url() === url), 'page');
    const page = pages().find(p => p.url() === url); await page.waitForLoadState('load'); await delay(500);
    const b = await page.locator('#en').boundingBox();
    await page.mouse.move(b.x + 2, b.y + b.height / 2); await page.mouse.down(); await page.mouse.move(b.x + b.width - 2, b.y + b.height / 2, { steps: 8 }); await page.mouse.up();
    await delay(600);
    const cdp = await page.context().newCDPSession(page);
    const text = n => n.nodeType === 3 && /Przetłumacz/.test(n.nodeValue);
    let btn; await wait(async () => (btn = await find(cdp, text)), 'button');
    const { model } = await cdp.send('DOM.getBoxModel', { nodeId: btn.parentId });
    const [x1, y1, , , x3, y3] = model.content; await page.mouse.click((x1 + x3) / 2, (y1 + y3) / 2);
    let result;
    await wait(async () => { const p = await find(cdp, n => n.nodeName === 'P' && n.attributes && !n.attributes.includes('loading') && (n.children || []).some(c => c.nodeType === 3 && /lis|pies|brąz|leniw|Nie udało/i.test(c.nodeValue))); if (p) result = p.children.find(c => c.nodeType === 3).nodeValue; return p; }, 'translation', 20000);
    console.log('TRANSLATION:', result);
    if (/Nie udało/.test(result)) process.exitCode = 1;
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); server.close(); }
})();
