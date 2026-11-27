// E2E for the 0.22.1 first-run setup: hidden tab buttons, localized profile name, animated steps, import cards (fixture data only).
const assert = require('node:assert');
require('./legacy-env16.cjs'); delete process.env.ORBIT_TEST_SKIP_SETUP;
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `setup22-${Date.now()}`), importRoot = path.join(profile, 'import-root'), shots = path.join(project, 'work', 'shots22');
const lang = process.argv[2] || 'pl';
let app, browser, shell; const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
async function wait(fn, label, ms = 30000) { const end = Date.now() + ms; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch {} await delay(150); } throw new Error('timeout ' + label); }
(async () => { try {
  await fs.mkdir(profile, { recursive: true }); await fs.mkdir(shots, { recursive: true }); execFileSync('python', [path.join(project, 'qa/fixture20.py'), importRoot]);
  app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_IMPORT_ROOT: importRoot, ORBIT_TEST_UI_LANGUAGE: lang, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9672 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
  await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9672'); return true; } catch { return false; } }, 'cdp');
  shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
  await wait(async () => (await act('state')).appPanel?.route === 'welcome', 'welcome');
  const p = await wait(() => pages().find(p => p.url().includes('/panels/welcome')), 'panel');
  await delay(1500);
  const bar = (await shell.evaluate(() => [...document.querySelectorAll('.titlebar > *')].filter(e => !e.matches('.drag-space,.window-buttons')).map(e => getComputedStyle(e).visibility))); assert.ok(bar.length && bar.every(v => v === 'hidden'), 'tab buttons hidden during setup');
  const shot = async n => { await delay(1200); await p.screenshot({ path: path.join(shots, `setup-${lang}-${n}.png`) }); };
  await shot(0);
  assert.equal(await p.$eval('#setup-name16', e => e.value), lang === 'pl' ? 'Osobisty' : 'Personal');
  await p.selectOption('#setup-language16', 'de'); await wait(async () => (await p.$eval('#setup-name16', e => e.value)) === 'Persönlich', 'name follows language'); await p.selectOption('#setup-language16', lang);
  assert.ok(await p.$eval('[data-setup-step="0"]', e => e.classList.contains('x22-in')), 'step animates');
  for (let i = 1; i <= 3; i++) { await p.click('#setup-next16'); await shot(i); }
  await wait(() => p.$$eval('.x22-si-card', c => c.length > 0), 'cards');
  await p.click('.x22-si-card'); await delay(800); await shot('3b');
  await p.click('#x22-si-go'); await wait(() => p.$eval('#x22-si-status', e => e.classList.contains('ok')), 'imported'); await shot('3c');
  assert.match(await p.textContent('#x22-si-status'), lang === 'pl' ? /Przeniesiono 5 zakładek/ : /Moved 5 bookmarks/); assert.ok(await p.$eval('.x22-si-card', e => e.classList.contains('done'))); assert.equal((await act('state')).bookmarks.length, 5);
  await p.click('#setup-next16'); await delay(300); await p.screenshot({ path: path.join(shots, `setup-${lang}-4a.png`) }); await shot(4);
  await p.click('#setup-back16'); await delay(250); await p.screenshot({ path: path.join(shots, `setup-${lang}-back.png`) });
  assert.equal(await p.$$eval('#setup-progress16 b svg', x => x.length), 3, 'completed steps show checks');
  console.log('setup22: OK');
} catch (e) { console.error(e); process.exitCode = 1; } finally { if (browser) await browser.close().catch(() => {}); if (app) app.kill(); } })();
