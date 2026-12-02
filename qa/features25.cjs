// E2E checks for Orbit 0.24: dragging tabs into a new order (and into split
// view), Orbit pages switching without a flash, the new screenshot editor and
// clipboard copy, Orbit-styled page prompts (alert/confirm/prompt, HTTP
// sign-in, opening apps) and Orbit's own password manager — fixtures only.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features25-${Date.now()}`);
let app, browser, shell;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panelOf = route => pages().find(p => p.url().startsWith('https://orbit.shell/panels/' + route + '?'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(60); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
const SECRET = 'Sekret-25!';
const server = http.createServer((q, r) => {
  r.setHeader('Content-Type', 'text/html;charset=utf-8');
  if (q.url.startsWith('/auth')) {
    if (q.headers.authorization === 'Basic ' + Buffer.from('ola:tajne').toString('base64')) { r.end('<title>Witaj</title><h1>Witaj w strefie</h1>'); return; }
    r.statusCode = 401; r.setHeader('WWW-Authenticate', 'Basic realm="Strefa testowa"'); r.end('<title>401</title>no'); return;
  }
  if (q.url.startsWith('/login')) { r.end(`<title>Logowanie</title><form id="f" action="/done" method="post"><input id="u" name="u" autocomplete="username"><input id="p" name="p" type="password"><button id="b">Zaloguj</button></form>`); return; }
  if (q.url.startsWith('/done')) { q.resume(); q.on('end', () => r.end('<title>Zalogowano</title><h1>Zalogowano</h1>')); return; }
  r.end(`<title>Strona ${q.url}</title><body style="margin:0;background:#cfe3f7;font:28px system-ui;padding:40px"><h1>Strona ${q.url}</h1></body>`);
});
const snap = async (pg, name) => { if (process.env.SHOTS25) await pg.screenshot({ path: path.join(project, 'work', `shot25-${name}.png`) }).catch(() => {}); };
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const loaded = url => wait(async () => (await state()).tabs.some(t => t.url === url && !t.loading), 'load ' + url);
// Playwright closes page dialogs itself unless someone listens: leave them to Orbit
const webPage = async url => { const p = await wait(() => pages().find(p => p.url() === url), 'page ' + url); if (!p.__orbit25) { p.__orbit25 = true; p.on('dialog', () => {}); } return p; };
async function promptPanel(kind) {
  await wait(async () => { const s = await state(); return s.appPanel?.route === 'prompt25' && s.appPanel.ready && s.x25.prompts.some(p => p.kind === kind); }, 'prompt ' + kind);
  const p = await wait(() => panelOf('prompt25'), 'prompt panel');
  await p.locator('.q25-' + kind).waitFor({ state: 'visible' });
  return p;
}
(async () => {
  try {
    await fs.mkdir(profile, { recursive: true });
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ uiLanguage: 'pl', setupComplete: true, showBookmarks: false, animations: true, nativeFrame: false }));
    await new Promise(r => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${server.address().port}`;
    app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9670 --remote-debugging-address=127.0.0.1' }, stdio: 'ignore' });
    await wait(async () => { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9670'); return true; } catch { return false; } }, 'cdp', 45000);
    shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
    await wait(async () => (await state()).ready, 'ready');
    const errors = []; shell.on('pageerror', e => errors.push(e.message));

    /* ---------- tab drag ---------- */
    await act('navigate', base + '/a'); await loaded(base + '/a');
    for (const n of ['b', 'c', 'd']) { await act('new-tab-url', base + '/' + n); await loaded(base + '/' + n); }
    const order = async () => (await state()).tabs.map(t => t.url.replace(base + '/', ''));
    assert.deepEqual(await order(), ['a', 'b', 'c', 'd']);
    await act('select-tab', (await state()).tabs[3].id); await delay(300);
    const rects = await shell.$$eval('#tabs>.tab', els => els.map(e => { const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width }; }));
    await shell.mouse.move(rects[0].x, rects[0].y); await shell.mouse.down();
    await shell.mouse.move(rects[0].x + 20, rects[0].y, { steps: 3 });
    await shell.mouse.move(rects[2].x + 12, rects[2].y + 3, { steps: 8 });
    const mid = await shell.$$eval('#tabs>.tab', els => els.map(e => ({ lifted: e.classList.contains('tab25-lifted'), t: e.style.transform })));
    assert.ok(mid[0].lifted && /translate\(\d/.test(mid[0].t), 'dragged tab follows the pointer: ' + JSON.stringify(mid));
    assert.ok(/translateX\(-/.test(mid[1].t) && /translateX\(-/.test(mid[2].t) && !mid[3].t, 'neighbours slide aside: ' + JSON.stringify(mid));
    await snap(shell, 'drag');
    await shell.mouse.up();
    await wait(async () => JSON.stringify(await order()) === JSON.stringify(['b', 'c', 'a', 'd']), 'new order');
    await delay(350);
    const dom = await shell.$$eval('#tabs>.tab', els => els.map(e => e.style.transform + e.className));
    assert.ok(dom.every(c => !/translate|tab25-/.test(c)), 'no leftovers after the drop: ' + dom);
    { const s = await state(); assert.equal(s.tabs.find(t => t.id === s.activeId).url, base + '/d', 'drag is not a click'); }
    ok('kartę można przeciągnąć w nowe miejsce, sąsiednie karty płynnie się rozsuwają');
    // back to the front
    const r2 = await shell.$$eval('#tabs>.tab', els => els.map(e => { const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; }));
    await shell.mouse.move(r2[2].x, r2[2].y); await shell.mouse.down(); await shell.mouse.move(r2[0].x - 30, r2[0].y, { steps: 10 }); await shell.mouse.up();
    await wait(async () => JSON.stringify(await order()) === JSON.stringify(['a', 'b', 'c', 'd']), 'order restored');
    // Escape cancels a drag
    await delay(300);
    await shell.mouse.move(r2[1].x, r2[1].y); await shell.mouse.down(); await shell.mouse.move(r2[3].x, r2[3].y, { steps: 8 }); await shell.keyboard.press('Escape'); await shell.mouse.up(); await delay(400);
    assert.deepEqual(await order(), ['a', 'b', 'c', 'd']);
    ok('Escape anuluje przeciąganie karty');
    // pull a tab down onto the page: split view
    await delay(300);
    const r3 = await shell.$$eval('#tabs>.tab', els => els.map(e => { const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; }));
    await shell.mouse.move(r3[1].x, r3[1].y); await shell.mouse.down();
    await shell.mouse.move(r3[1].x + 40, r3[1].y + 260, { steps: 12 });
    await wait(async () => (await state()).tools.dragging && await shell.evaluate(() => !document.querySelector('#split-drop').hidden), 'split drop zone');
    const right = await shell.$eval('#split-drop [data-side=right]', e => { const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; });
    await shell.mouse.move(right.x, right.y, { steps: 6 });
    assert.ok(await shell.$eval('#split-drop [data-side=right]', e => e.classList.contains('over')));
    await shell.mouse.up();
    await wait(async () => { const s = await state(); return s.tools.split && !s.tools.dragging; }, 'split created');
    assert.ok(await shell.evaluate(() => document.querySelector('#split-drop').hidden));
    await act('split-exit'); await wait(async () => !(await state()).tools.split, 'split closed');
    ok('przeciągnięcie karty w dół na stronę otwiera podzielony widok');

    /* ---------- pages switch without a flash ---------- */
    await act('select-tab', (await state()).tabs[0].id);
    await act('rail-open', 'orbit://menu'); await wait(async () => { const s = await state(); return s.appPanel?.route === 'menu' && s.appPanel.ready; }, 'menu');
    await act('rail-open', 'orbit://settings');
    const seen = [];
    for (let i = 0; i < 25; i++) { const a = (await state()).appPanel; seen.push(a && a.route + ':' + a.ready); await delay(8); }
    assert.ok(seen.every(v => v && v.endsWith(':true')), 'panel stays shown while switching: ' + seen.join(','));
    assert.ok(seen.at(-1).startsWith('settings'));
    const sp = await wait(() => panelOf('settings'), 'settings panel');
    await act('rail-open', 'orbit://downloads');
    const anims = await sp.evaluate(() => document.getAnimations().filter(a => a.playState === 'running').length);
    assert.equal(anims, 0, 'nothing fades in');
    ok('przejście między stronami Orbit nie miga (panel nie znika, brak animacji wejścia)');
    await act('app-close'); await delay(300);

    /* ---------- page prompts ---------- */
    await act('navigate', base + '/dialogs'); await loaded(base + '/dialogs');
    let web = await webPage(base + '/dialogs');
    await web.evaluate(() => { setTimeout(() => { window.__a = confirm('Czy na pewno?\nDruga linia'); }, 0); });
    let p = await promptPanel('confirm');
    assert.equal(await p.locator('.q25-message').textContent(), 'Czy na pewno?\nDruga linia');
    assert.ok((await p.locator('.q25-title strong').textContent()).startsWith('127.0.0.1'));
    await p.locator('.q25-ok').click();
    await wait(async () => (await web.evaluate(() => window.__a)) === true, 'confirm true');
    await wait(async () => (await state()).appPanel?.route !== 'prompt25', 'prompt closed');
    await web.evaluate(() => { setTimeout(() => { window.__b = confirm('Escape?'); }, 0); });
    p = await promptPanel('confirm'); await p.keyboard.press('Escape');
    await wait(async () => (await web.evaluate(() => window.__b)) === false, 'escape = cancel');
    await web.evaluate(() => { setTimeout(() => { window.__c = prompt('Imię?', 'Ala'); }, 0); });
    p = await promptPanel('prompt');
    assert.equal(await p.locator('.q25-input').inputValue(), 'Ala');
    await p.locator('.q25-input').fill('Ola'); await p.keyboard.press('Enter');
    await wait(async () => (await web.evaluate(() => window.__c)) === 'Ola', 'prompt answer');
    ok('alert/confirm/prompt wyglądają jak Orbit i zwracają odpowiedź stronie');
    await web.evaluate(() => { setTimeout(() => { alert('Pierwszy'); window.__d = 1; }, 0); });
    p = await promptPanel('alert');
    await p.locator('.q25-check input').check(); await p.locator('.q25-ok').click();
    await wait(async () => (await web.evaluate(() => window.__d)) === 1, 'alert done');
    assert.equal(await web.evaluate(() => { alert('Drugi'); alert('Trzeci'); return confirm('?'); }), false);
    assert.equal((await state()).x25.prompts.length, 0);
    ok('„nie pozwalaj tej stronie otwierać kolejnych okien” wycisza zasypywanie oknami');

    await act('navigate', base + '/auth');
    p = await promptPanel('auth');
    await snap(p, 'auth');
    assert.ok((await p.locator('.q25-lead').first().textContent()).includes('Strefa testowa'));
    await p.locator('.q25-input').nth(0).fill('ola'); await p.locator('.q25-input').nth(1).fill('tajne'); await p.keyboard.press('Enter');
    await wait(async () => (await state()).tabs.some(t => t.title === 'Witaj'), 'signed in');
    ok('logowanie HTTP (Basic) w oknie Orbit');

    await act('navigate', base + '/ext'); await loaded(base + '/ext');
    web = await webPage(base + '/ext');
    await web.evaluate(() => { location.href = 'mailto:test@example.invalid'; });
    const ext = await wait(async () => (await state()).x25.prompts.some(p => p.kind === 'external'), 'external prompt', 5000).catch(() => false);
    if (ext) {
      p = await promptPanel('external');
      assert.ok((await p.locator('.q25-lead code').textContent()) === 'mailto:');
      await p.locator('.q25-cancel').click(); // never opens a real app in tests
      await wait(async () => !(await state()).x25.prompts.length, 'external closed');
      ok('pytanie o otwarcie aplikacji (mailto:) w stylu Orbit');
    } else console.log('  - brak zarejestrowanej aplikacji dla mailto: — pominięto');

    /* ---------- passwords ---------- */
    await act('navigate', base + '/login'); await loaded(base + '/login');
    web = await webPage(base + '/login');
    await web.locator('#u').fill('ola'); await web.locator('#p').fill(SECRET); await web.locator('#b').click();
    p = await promptPanel('password');
    await snap(p, 'password');
    assert.equal(await p.locator('.q25-input').inputValue(), 'ola');
    assert.ok(!(await p.content()).includes(SECRET), 'the prompt never gets the password');
    assert.ok(!JSON.stringify(await state()).includes(SECRET), 'state never has the password');
    await p.locator('.q25-ok').click();
    const vaultFile = path.join(profile, 'passwords25.json');
    const vault = await wait(async () => JSON.parse(await fs.readFile(vaultFile, 'utf8')), 'vault saved');
    assert.equal(vault.logins.length, 1); assert.equal(vault.logins[0].origin, base); assert.equal(vault.logins[0].user, 'ola');
    assert.ok(!(await fs.readFile(vaultFile, 'utf8')).includes(SECRET), 'password encrypted on disk');
    ok('Orbit proponuje zapisanie hasła po zalogowaniu i szyfruje je na dysku');
    await act('navigate', base + '/login?again'); await loaded(base + '/login?again');
    web = await webPage(base + '/login?again');
    await delay(1500);
    assert.equal(await web.locator('#p').inputValue(), '', 'the password waits for a click or a key press');
    await web.locator('#u').click();
    await wait(async () => (await web.locator('#p').inputValue()) === SECRET && (await web.locator('#u').inputValue()) === 'ola', 'autofill');
    await web.locator('#b').click(); await loaded(base + '/done'); await delay(1200);
    assert.ok(!(await state()).x25.prompts.length, 'no second question for the same password');
    ok('zapisane hasło uzupełnia się samo, bez ponownego pytania');
    p = await (async () => { await act('navigate', 'orbit://passwords'); await wait(async () => { const s = await state(); return s.appPanel?.route === 'passwords' && s.appPanel.ready; }, 'passwords'); return panelOf('passwords'); })();
    await p.locator('.pw25-row').first().waitFor();
    assert.equal(await p.locator('.pw25-site b').first().textContent(), base.replace('http://', ''));
    assert.ok(!(await p.content()).includes(SECRET));
    await p.locator('.pw25-icon').nth(0).click();
    await p.waitForFunction(s => document.querySelector('.pw25-secret.shown')?.textContent === s, SECRET);
    await p.locator('.pw25-icon').nth(0).click(); await p.waitForFunction(() => !document.querySelector('.pw25-secret.shown')); await snap(p, 'passwords'); await p.locator('.pw25-icon').nth(0).click(); await p.waitForFunction(() => document.querySelector('.pw25-secret.shown'));
    await p.locator('.pw25-icon').nth(0).click();
    await p.waitForFunction(() => !document.querySelector('.pw25-secret.shown'));
    await p.locator('.pw25-icon').nth(1).click();
    await wait(async () => (await state()).x25.testClip?.kind === 'text' && (await state()).x25.testClip.chars === SECRET.length, 'copy password');
    await p.locator('.pw25-icon').nth(3).click();
    await p.waitForFunction(() => !document.querySelector('.pw25-row'));
    assert.equal(JSON.parse(await fs.readFile(vaultFile, 'utf8')).logins.length, 0);
    ok('strona Hasła: pokaż, kopiuj i usuń hasło');
    const sset = await (async () => { await act('navigate', 'orbit://settings'); await wait(async () => (await state()).appPanel?.route === 'settings' && (await state()).appPanel.ready, 'settings'); return panelOf('settings'); })();
    await sset.waitForSelector('#s25-passwords a[href="orbit://passwords"]', { state: 'attached' });
    await sset.waitForSelector('#s25-copy[aria-checked=true]', { state: 'attached' });
    ok('ustawienia: Zarządzaj hasłami i kopiowanie zrzutów do schowka');
    await act('app-close');

    /* ---------- screenshot editor ---------- */
    await act('navigate', base + '/shot'); await loaded(base + '/shot'); await delay(500);
    await act('capture-start');
    await wait(async () => (await state()).tools.capture.selecting && (await state()).appPanel?.ready, 'capture selector');
    p = await wait(() => panelOf('capture-select'), 'selector');
    await p.waitForFunction(() => document.querySelector('#capture-selection').width > 100);
    const c = await p.locator('#capture-selection').boundingBox();
    await p.mouse.move(c.x + c.width * .1, c.y + c.height * .1); await p.mouse.down(); await p.mouse.move(c.x + c.width * .7, c.y + c.height * .7, { steps: 4 }); await p.mouse.up();
    await wait(async () => (await state()).appPanel?.route === 'capture-toast', 'toast');
    const s1 = await state();
    assert.equal(s1.x25.testClip.kind, 'image'); assert.ok(s1.x25.testClip.bytes > 1000);
    p = await wait(() => panelOf('capture-toast'), 'toast panel');
    await p.waitForFunction(() => document.querySelector('#cap25-toast-pill') && !document.querySelector('#cap25-toast-pill').hidden);
    ok('nowy zrzut od razu trafia do schowka (z informacją na miniaturze)');
    await p.locator('#capture-toast-open').click();
    await wait(async () => (await state()).appPanel?.route === 'capture-editor', 'editor');
    p = await wait(() => panelOf('capture-editor'), 'editor panel');
    await p.waitForFunction(() => document.querySelector('#cap25-canvas').width > 10);
    assert.ok(await p.locator('.cap25-bar').isVisible());
    assert.equal(await p.locator('[data-tool25]').count(), 7);
    await p.waitForFunction(() => !document.getAnimations().some(a => a.playState === 'running'));
    const cv = p.locator('#cap25-canvas'), b = await cv.boundingBox();
    const px = (x, y) => cv.evaluate((c, [x, y]) => [...c.getContext('2d').getImageData(Math.round(c.width * x), Math.round(c.height * y), 1, 1).data], [x, y]);
    const before = await px(.4, .3);
    await p.locator('[data-tool25=rect]').click();
    await p.mouse.move(b.x + b.width * .3, b.y + b.height * .3); await p.mouse.down(); await p.mouse.move(b.x + b.width * .5, b.y + b.height * .5, { steps: 5 }); await p.mouse.up();
    assert.notDeepEqual(await px(.4, .3), before, 'rectangle drawn');
    await p.keyboard.press('Control+z'); assert.deepEqual(await px(.4, .3), before, 'undo');
    await p.keyboard.press('Control+y'); assert.notDeepEqual(await px(.4, .3), before, 'redo');
    await p.keyboard.press('t'); assert.equal(await p.locator('[data-tool25=text]').getAttribute('aria-pressed'), 'true');
    await p.mouse.click(b.x + b.width * .2, b.y + b.height * .8);
    await p.locator('.cap25-text').waitFor(); await p.keyboard.type('Hej'); await p.keyboard.press('Enter');
    await p.waitForFunction(() => !document.querySelector('.cap25-text'));
    const full = await p.locator('#cap25-size').textContent();
    await p.keyboard.press('c');
    await p.mouse.move(b.x + b.width * .1, b.y + b.height * .1); await p.mouse.down(); await p.mouse.move(b.x + b.width * .6, b.y + b.height * .6, { steps: 4 }); await p.mouse.up();
    await p.locator('#cap25-crop-bar').waitFor({ state: 'visible' });
    await snap(p, 'editor');
    await p.keyboard.press('Enter');
    await p.waitForFunction(f => document.querySelector('#cap25-size').textContent !== f, full);
    const copiedBefore = (await state()).x25.testClip.bytes;
    await p.locator('#cap25-copy').click();
    await wait(async () => { const t = (await state()).x25.testClip; return t.kind === 'image' && t.bytes !== copiedBefore; }, 'copy edited');
    await p.waitForFunction(() => document.querySelector('#cap25-status').classList.contains('show'));
    ok('nowy edytor: ramka, tekst w miejscu kliknięcia, cofnij/ponów, przycinanie i „Kopiuj”');
    await act('app-close');
    await wait(async () => (await state()).tools.capture.version === 0, 'released');
    assert.equal(await p.locator('#cap25-canvas').evaluate(c => c.width), 1);
    ok('zamknięcie edytora zwalnia pamięć zrzutu');

    assert.deepEqual(errors, []);
    await fs.writeFile(path.join(project, 'work/features25-tests.json'), JSON.stringify({ version: (await state()).versions.orbit, passed }, null, 2));
    console.log(`features25: ${passed} checks passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { server.close(); if (browser) await browser.close().catch(() => {}); if (app) app.kill(); }
})();
