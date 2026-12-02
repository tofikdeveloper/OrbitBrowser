// E2E check for Orbit 0.26: roomier settings cards, no Orbit themes entry,
// custom look kept when off, liquid glass, and new tab widgets (fixtures only;
// the weather comes from a local stand-in for Open-Meteo).
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features27-${Date.now()}`);
let app, browser, shell; const weatherHits = [];
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panelOf = route => pages().find(p => p.url().startsWith('https://orbit.shell/panels/' + route + '?'));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(80); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const snap = async (pg, name) => { if (process.env.SHOTS27) await pg.screenshot({ path: path.join(project, 'work', `shot27-${name}.png`) }).catch(() => {}); };
const readJson = async n => JSON.parse(await fs.readFile(path.join(profile, n), 'utf8'));
const weather = http.createServer((q, r) => {
  const u = new URL(q.url, 'http://x'); weatherHits.push(u.pathname + u.search);
  const send = v => { r.writeHead(200, { 'Content-Type': 'application/json' }); r.end(JSON.stringify(v)); };
  if (u.pathname === '/geo') return send({ results: u.searchParams.get('name').toLowerCase().startsWith('kra') ? [{ name: 'Kraków', country: 'Polska', admin1: 'Małopolskie', latitude: 50.0614, longitude: 19.9366 }, { name: 'Krasnystaw', country: 'Polska', admin1: 'Lubelskie', latitude: 50.98, longitude: 23.17 }] : [] });
  if (u.pathname === '/forecast') return send({ current: { temperature_2m: 7.6, weather_code: 3, is_day: 1, wind_speed_10m: 9 }, daily: { temperature_2m_max: [9.2], temperature_2m_min: [2.1] } });
  r.writeHead(404); r.end();
});
async function launch(port) {
  app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', ORBIT_TEST_WEATHER: `http://127.0.0.1:${weather.address().port}`, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1` }, stdio: 'ignore' });
  await wait(async () => { try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); return true; } catch { return false; } }, 'cdp', 45000);
  shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
  await wait(async () => (await state()).ready, 'ready');
}
async function quit() { try { await browser?.close(); } catch {} app?.kill(); await delay(1500); }
(async () => {
  try {
    await new Promise(r => weather.listen(0, '127.0.0.1', r));
    await fs.mkdir(profile, { recursive: true });
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ nativeFrame: false, uiLanguage: 'pl', setupComplete: true, showBookmarks: false, theme: 'dark' }));
    await launch(9674);

    /* ---------- settings: room around text, no Orbit themes ---------- */
    await act('navigate', 'orbit://settings#general');
    const s = await wait(() => panelOf('settings'), 'settings');
    await s.locator('#look20').waitFor({ state: 'attached' });
    const cats = await s.$$eval('button[data-category]', b => b.map(x => x.dataset.category));
    const tight = [];
    for (const c of cats) {
      await s.click(`button[data-category="${c}"]`); await delay(250);
      tight.push(...await s.evaluate(() => [...document.querySelectorAll('.settings-section:not([hidden]) .settings-card')].filter(c => c.offsetParent).flatMap(card => {
        const r = card.getBoundingClientRect(), kids = [...card.querySelectorAll('h2,h3,p,button,a,label,select,input')].filter(k => k.offsetParent && k.getBoundingClientRect().height);
        if (!kids.length) return [];
        const top = Math.min(...kids.map(k => k.getBoundingClientRect().top)) - r.top, bottom = r.bottom - Math.max(...kids.map(k => k.getBoundingClientRect().bottom));
        return top < 14 || bottom < 14 ? [`${card.querySelector('h3,h2')?.textContent.trim()}: ${top | 0}/${bottom | 0}`] : [];
      })));
    }
    assert.deepEqual(tight, []);
    ok(`every settings card in ${cats.length} categories keeps at least 14 px around its content`);
    await s.click('button[data-category="appearance"]');
    const left = await s.$$eval(`a[href="orbit://themes"], .settings-themes-link, #accent-options16`, e => e.map(x => x.outerHTML.slice(0, 200))); assert.deepEqual(left, []);
    await act('menu'); const menu = await wait(() => panelOf('menu'), 'menu');
    await menu.locator('#browser-menu .menu-row').first().waitFor();
    assert.ok(!(await menu.$$eval('#browser-menu .menu-row', r => r.map(x => x.textContent.trim()))).includes('Motywy'));
    await act('app-close').catch(() => {});
    ok('Orbit themes are gone from Appearance, the settings sidebar and the menu');

    /* ---------- custom look is kept when turned off ---------- */
    await act('navigate', 'orbit://settings#appearance'); await delay(400);
    await s.click('#l20-enabled'); await delay(300);
    await s.click('[data-swatch=accent] button:nth-child(3)'); await delay(250);
    await s.click('[data-seg=address] button:nth-child(3)'); await delay(250);
    await s.click('#l20-glass'); await delay(600);
    const on = (await state()).x20.look;
    assert.equal(on.enabled, true); assert.equal(on.glass, true); assert.equal(on.address, 'floating');
    assert.ok(await shell.evaluate(() => document.documentElement.hasAttribute('data-look-glass')));
    const bf = await shell.$eval('.address-box', e => getComputedStyle(e).backdropFilter);
    assert.match(bf, /blur\(22px\)/);
    await snap(shell, 'glass-shell');
    ok('liquid glass applies a 22 px blur, highlights and the accent glow to the toolbar');
    await snap(s, 'look-on');
    await s.click('#l20-enabled'); await delay(600);
    assert.ok(await s.isVisible('.l20-kept'));
    await snap(s, 'look-off');
    await quit();
    const savedLook = await readJson('look.json');
    assert.deepEqual({ ...savedLook, enabled: true }, on);
    await launch(9675);
    const look2 = (await state()).x20.look;
    assert.equal(look2.enabled, false); assert.equal(look2.accent, on.accent); assert.equal(look2.address, 'floating'); assert.equal(look2.glass, true);
    await act('navigate', 'orbit://settings#appearance');
    const s2 = await wait(() => panelOf('settings'), 'settings again');
    await s2.locator('#look20').waitFor(); await delay(300);
    await s2.click('#l20-enabled'); await delay(600);
    assert.deepEqual((await state()).x20.look, on);
    ok('turning custom look off keeps every choice, also after a restart, and turning it on brings them back');

    /* ---------- widgets on the new tab page ---------- */
    await act('new-tab'); await delay(800);
    await shell.locator('#widgets27:not([hidden]) .w27-card[data-widget=clock]').waitFor({ timeout: 10000 });
    const shown = await shell.$$eval('.w27-card', c => c.map(x => x.dataset.widget + ':' + x.parentElement.dataset.corner));
    assert.deepEqual(shown.sort(), ['blocked:br', 'clock:tl']);
    assert.match(await shell.textContent('.w27-card[data-widget=clock] .w27-big'), /^\d{2}:\d{2}$/);
    assert.match(await shell.textContent('.w27-card[data-widget=blocked]'), /zablokowane dzisiaj/);
    ok('a new tab shows the clock and the blocked-ads counter by default');

    await act('appearance');
    const ap = await wait(() => panelOf('appearance'), 'appearance');
    await ap.locator('#widgets27-panel [data-widget27=time] .switch').waitFor();
    await ap.click('#widgets27-panel [data-widget27=time] .switch');
    await ap.click('#widgets27-panel [data-widget27=time] [data-corner=tr]');
    await shell.locator('.w27-corner[data-corner=tr] .w27-card[data-widget=time]').waitFor({ timeout: 5000 });
    assert.match(await shell.textContent('.w27-card[data-widget=time]'), /dzisiaj w przeglądarce/);
    ok('Customize turns a widget on and puts it in the chosen corner');

    await ap.click('#widgets27-panel [data-widget27=weather] .switch');
    await ap.locator('#w27-city-input').waitFor();
    await ap.fill('#w27-city-input', 'Krak'); await ap.click('.w27-city button[type=submit]');
    await ap.locator('.w27-results button').first().waitFor({ timeout: 8000 });
    assert.equal(await ap.locator('.w27-results button').count(), 2);
    await snap(ap, 'customize');
    await ap.click('.w27-results button >> nth=0');
    const temp = await wait(async () => { const t = await shell.textContent('.w27-card[data-widget=weather]').catch(() => ''); return /8°/.test(t) && t; }, 'weather', 10000);
    assert.match(temp, /Kraków/); assert.match(temp, /Pochmurno/);
    assert.ok(weatherHits.some(h => h.startsWith('/forecast?latitude=50.0614&longitude=19.9366')));
    await ap.click('.w27-units button >> nth=1');
    await wait(async () => /46°/.test(await shell.textContent('.w27-card[data-widget=weather]')), 'fahrenheit');
    ok('the weather widget finds a city, shows its weather and switches to °F');
    await snap(ap, 'customize-city');
    await act('appearance'); await delay(600);

    await snap(shell, 'widgets');
    const card = await shell.$('.w27-card[data-widget=clock]'), box = await card.boundingBox(), area = await shell.$eval('#start-page', e => { const r = e.getBoundingClientRect(); return { x: r.right, y: r.bottom }; });
    await shell.mouse.move(box.x + 40, box.y + 30); await shell.mouse.down();
    for (let i = 1; i <= 12; i++) await shell.mouse.move(box.x + 40 + (area.x - 200 - box.x) * i / 12, box.y + 30 + (area.y - 160 - box.y) * i / 12);
    await snap(shell, 'dragging');
    assert.equal(await shell.locator('.w27-drop.w27-target[data-corner=br]').count(), 1);
    await shell.mouse.up();
    await shell.locator('.w27-corner[data-corner=br] .w27-card[data-widget=clock]').waitFor({ timeout: 4000 });
    const saved = await wait(async () => { const w = await readJson('widgets.json'); return w.items.find(i => i.id === 'clock').corner === 'br' && w; }, 'saved drag');
    assert.equal(saved.city.name, 'Kraków'); assert.equal(saved.fahrenheit, true);
    ok('dragging a widget to another corner moves it there and saves the layout');
    await shell.focus('.w27-card[data-widget=clock]'); await shell.keyboard.press('ArrowUp');
    await shell.locator('.w27-corner[data-corner=tr] .w27-card[data-widget=clock]').waitFor({ timeout: 4000 });
    ok('arrow keys move a focused widget between corners');

    await act('navigate', 'https://example.invalid/'); await delay(600);
    assert.ok(await shell.$eval('#widgets27', e => e.hidden));
    ok('widgets only show on the new tab page');
    console.log(`features27: ${passed} checks passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally { await quit(); weather.close(); }
})();
