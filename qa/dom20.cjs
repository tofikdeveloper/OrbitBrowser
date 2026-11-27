require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `dom20-${Date.now()}`);
let app, browser, shell; const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
async function wait(fn, ms = 30000) { const end = Date.now() + ms; while (Date.now() < end) { try { if (await fn()) return; } catch {} await delay(100); } throw new Error('timeout'); }
(async () => { try {
  await fs.mkdir(profile, { recursive: true });
  app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9641 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
  await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9641'); return true; } catch { return false; } });
  await wait(() => (shell = pages().find(p => p.url().startsWith('https://orbit.shell/index.html'))));
  await wait(async () => (await act('state')).ready);
  await act('preferences', { uiLanguage: 'pl' });
  for (const route of process.argv.slice(2)) {
    await act('navigate', 'orbit://' + route); await delay(1800);
    const p = pages().find(p => p.url().includes('/panels/'));
    const out = await p.evaluate(r => { const root = document.querySelector('#page-' + r.split('#')[0]) || document.body; const lines = []; const walk = (e, d) => { if (d > 7 || lines.length > 260) return; const cls = e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).join('.') : ''; const txt = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent.trim()).join(' ').slice(0, 40); lines.push('  '.repeat(d) + e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + cls + (e.hidden ? ' [hidden]' : '') + (txt ? ' "' + txt + '"' : '')); for (const c of e.children) if (!['svg', 'SCRIPT'].includes(c.tagName)) walk(c, d + 1); }; walk(root, 0); return document.body.className + ' ' + document.body.dataset.page + '\n' + lines.join('\n'); }, route);
    console.log('=== ' + route + '\n' + out);
    await act('app-close');
  }
} catch (e) { console.error(e); process.exitCode = 1; } finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); } })();
