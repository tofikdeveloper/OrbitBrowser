// E2E check for Orbit 0.25: orbit://phone — a stand-in phone (this script)
// pairs from the page's QR data and syncs over the encrypted protocol that
// Orbit for Android uses. Fixtures only; Orbit listens on 127.0.0.1 in tests.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), crypto = require('node:crypto'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features26-${Date.now()}`);
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panelOf = route => pages().find(p => p.url().startsWith('https://orbit.shell/panels/' + route + '?'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(80); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const AAD = Buffer.from('orbit-sync-v1');
const seal = (key, obj, iv = crypto.randomBytes(12)) => { const c = crypto.createCipheriv('aes-256-gcm', key, iv); c.setAAD(AAD); const ct = Buffer.concat([c.update(JSON.stringify(obj)), c.final()]); return Buffer.concat([iv, ct, c.getAuthTag()]); };
const unseal = (key, b) => { const d = crypto.createDecipheriv('aes-256-gcm', key, b.subarray(0, 12)); d.setAAD(AAD); d.setAuthTag(b.subarray(b.length - 16)); return JSON.parse(Buffer.concat([d.update(b.subarray(12, b.length - 16)), d.final()]).toString()); };
const post = (host, port, body, p = '/orbit-sync') => new Promise((res, rej) => { const q = http.request({ host, port, path: p, method: 'POST', headers: { 'Content-Type': 'application/octet-stream', 'Content-Length': body.length } }, r => { const parts = []; r.on('data', d => parts.push(d)); r.on('end', () => res({ status: r.statusCode, body: Buffer.concat(parts) })); }); q.on('error', rej); q.end(body); });
const snap = async (pg, name) => { if (process.env.SHOTS26) await pg.screenshot({ path: path.join(project, 'work', `shot26-${name}.png`) }).catch(() => {}); };
const now = () => Math.floor(Date.now() / 1000);
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ uiLanguage: 'pl', setupComplete: true, showBookmarks: false }));
    await fs.writeFile(path.join(profile, 'bookmarks.json'), JSON.stringify([{ url: 'https://desk.example/', title: 'Biurko', folder: 'Pasek zakładek', createdAt: 1 }, { url: 'https://both.example/', title: 'Wspólna', folder: 'Pasek zakładek', createdAt: 1 }]));
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9671 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9671'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');

    /* ---------- page and pairing code ---------- */
    await act('navigate', 'orbit://phone');
    const panel = await wait(() => panelOf('phone'), 'phone panel');
    await panel.locator('#ph26-code svg[role=img]').waitFor({ state: 'visible', timeout: 15000 });
    const pair = await panel.$eval('#ph26-code', e => e.dataset.test);
    const u = new URL(pair);
    assert.equal(u.protocol, 'orbit:'); assert.equal(u.hostname, 'pair');
    const host = u.searchParams.get('h'), port = +u.searchParams.get('p'), key = Buffer.from(u.searchParams.get('k'), 'base64url');
    assert.equal(host, '127.0.0.1'); assert.ok(port > 0); assert.equal(key.length, 32);
    assert.match(u.searchParams.get('n'), /^Orbit/);
    assert.match(await panel.textContent('#ph26-status'), new RegExp('127\\.0\\.0\\.1:' + port));
    ok('orbit://phone shows a QR code with address, port and a 256-bit key');
    await snap(panel, 'code');

    /* ---------- rejected requests ---------- */
    assert.equal((await post(host, port, seal(crypto.randomBytes(32), { v: 1, time: now() }))).status, 403);
    assert.equal((await post(host, port, seal(key, { v: 2, time: now() }))).status, 400);
    assert.equal((await post(host, port, seal(key, { v: 1, time: now() - 3600 }))).status, 400);
    assert.equal((await post(host, port, seal(key, { v: 1, time: now() }), '/other')).status, 404);
    ok('wrong key, old protocol, stale clock and other paths are refused');

    /* ---------- a sync ---------- */
    const msg = { v: 1, device: 'Orbit · Pixel Test', time: now(), bookmarks: [{ url: 'https://phone.example/a', title: 'Z telefonu' }, { url: 'https://both.example/', title: 'Wspólna' }, { url: 'javascript:alert(1)', title: 'zła' }], tabs: [{ url: 'https://tab.example/1', title: 'Karta jeden' }, { url: 'https://tab.example/2', title: 'Karta dwa' }, { url: 'file:///C:/x', title: 'plik' }] };
    const body = seal(key, msg);
    const r = await post(host, port, body);
    assert.equal(r.status, 200);
    const theirs = unseal(key, r.body);
    assert.equal(theirs.v, 1); assert.ok(Math.abs(theirs.time - now()) < 30);
    assert.match(theirs.device, /^Orbit/);
    assert.deepEqual(theirs.bookmarks.map(b => b.url).sort(), ['https://both.example/', 'https://desk.example/']);
    assert.ok(Array.isArray(theirs.tabs));
    ok("the phone gets this computer's bookmarks and tabs, encrypted");
    assert.equal((await post(host, port, body)).status, 409);
    ok('a replayed request is refused');
    const saved = await wait(async () => { const b = JSON.parse(await fs.readFile(path.join(profile, 'bookmarks.json'), 'utf8')); return b.length === 3 && b; }, 'bookmarks merged');
    const added = saved.find(b => b.url === 'https://phone.example/a');
    assert.equal(added.folder, 'Telefon'); assert.equal(added.title, 'Z telefonu');
    ok('new phone bookmarks land in the “Telefon” folder, without duplicates or unsafe links');
    await panel.locator('#ph26-last:not([hidden])').waitFor({ timeout: 10000 });
    assert.equal(await panel.textContent('#ph26-device'), 'Orbit · Pixel Test');
    const rows = await panel.$$eval('.ph26-tab small', e => e.map(x => x.textContent));
    assert.deepEqual(rows, ['https://tab.example/1', 'https://tab.example/2']);
    ok("the page lists the phone's open tabs");
    await snap(panel, 'synced');
    const stored = JSON.parse(await fs.readFile(path.join(profile, 'phone.json'), 'utf8'));
    assert.ok(stored.key && !stored.key.includes(u.searchParams.get('k')), 'key is stored protected by Windows');
    ok('the pairing key is stored encrypted with DPAPI');

    /* ---------- new code ---------- */
    await panel.click('#ph26-reset'); await panel.click('#ph26-reset');
    const pair2 = await wait(async () => { const v = await panel.$eval('#ph26-code', e => e.dataset.test); return v && v !== pair && v; }, 'new code');
    const port2 = +new URL(pair2).searchParams.get('p');
    assert.equal((await post(host, port2, seal(key, { v: 1, time: now() }))).status, 403);
    ok('a new code disconnects the old phone');

    /* ---------- opening a phone tab ---------- */
    const r2 = await post(host, port2, seal(Buffer.from(new URL(pair2).searchParams.get('k'), 'base64url'), { ...msg, time: now() }));
    assert.equal(r2.status, 200);
    await panel.locator('.ph26-tab').first().waitFor({ timeout: 10000 });
    await panel.click('.ph26-tab');
    await wait(async () => (await state()).tabs.some(t => t.url.startsWith('https://tab.example/1')), 'phone tab opened');
    ok('clicking a phone tab opens it here');
    console.log(`features26: ${passed} checks passed`);
  } catch (e) { console.error('FAILED', e); process.exitCode = 1; }
  finally { try { await browser?.close(); } catch {} if (app) { try { process.kill(app.pid); } catch {} } }
})();
