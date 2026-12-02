// E2E check for the native frame (tab strip, toolbar and address bar drawn
// in Rust). The frame is clicked with window messages, so the real mouse,
// keyboard and clipboard are never used. Fixtures only: a local server.
require('./legacy-env16.cjs');
const assert = require('node:assert/strict');
const { chromium } = require('playwright-core'), { spawn, spawnSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `frame30-${Date.now()}`);
let app, browser, shell, base;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(100); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const routeOpen = async name => { try { if (JSON.parse(await fs.readFile(path.join(profile, 'page30.json'), 'utf8'))?.route === name) return true; } catch {} return (await state()).appPanel?.route === name; };
const active = async () => { const s = await state(); return s.tabs.find(t => t.id === s.activeId); };

const win = (op, hwnd, extra = []) => spawnSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'frame30-win.ps1'), '-Op', op, '-Hwnd', String(hwnd), ...extra], { encoding: 'utf8' }).stdout.trim();
const frame = async () => JSON.parse(await fs.readFile(path.join(profile, 'frame30-hits.json'), 'utf8'));
const menu = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'menu30.json'), 'utf8')); } catch { return null; } };
async function pick(label) {
  const m = await wait(menu, 'menu open');
  const r = m.rows.find(r => r.label === label);
  assert.ok(r, 'menu row ' + label + ' in ' + m.rows.map(r => r.label).join(' | '));
  win('up', m.hwnd, ['-X', String(Math.round(r.x)), '-Y', String(Math.round(r.y))]);
  await wait(async () => !(await menu()), 'menu closes after a choice');
}
const card = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'card30.json'), 'utf8')); } catch { return null; } };
async function press(c, label) {
  const b = c.blocks.find(b => b.label === label);
  assert.ok(b, label + ' in ' + c.blocks.map(b => b.label).join(' | '));
  win('up', c.hwnd, ['-X', String(Math.round(b.x)), '-Y', String(Math.round(b.y))]);
}
const suggest = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'suggest30.json'), 'utf8')); } catch { return null; } };
async function click(name, op = 'click') {
  const f = await wait(async () => { const f = await frame(); return f.hits.some(h => h.hit === name) && f; }, 'hit ' + name);
  const r = f.hits.find(h => h.hit === name);
  win(op, f.hwnd, ['-X', String(Math.round(r.x + r.w / 2)), '-Y', String(Math.round(r.y + r.h / 2))]);
}

const html = (title, body) => `<!doctype html><html><head><meta charset="utf-8"><title>${title}</title></head><body>${body}</body></html>`;
const server = http.createServer((q, r) => {
  const u = new URL(q.url, 'http://x');
  if (u.pathname === '/raport.txt') { r.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Disposition': 'attachment; filename="raport.txt"', 'Content-Length': '2048' }); return r.end('x'.repeat(2048)); }
  if (u.pathname === '/wolny.bin') {
    // a slow download that the test cancels
    r.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Disposition': 'attachment; filename="wolny.bin"', 'Content-Length': String(1024 * 400) });
    let sent = 0; const tick = setInterval(() => { if (r.destroyed || sent >= 400) { clearInterval(tick); return r.end(); } r.write(Buffer.alloc(1024)); sent++; }, 100);
    return q.on('close', () => clearInterval(tick));
  }
  r.writeHead(u.pathname === '/missing' ? 404 : 200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
  r.end(html(u.pathname === '/one' ? 'Strona pierwsza' : u.pathname === '/two' ? 'Strona druga' : 'Inna', '<h1>' + u.pathname + '</h1>'));
});

async function launch(cdp) {
  app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_DOWNLOAD_DIR: path.join(profile, 'pobrane'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${cdp} --remote-debugging-address=127.0.0.1 --mute-audio` }, stdio: 'ignore' });
  await wait(async () => { try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${cdp}`); return true; } catch { return false; } }, 'cdp', 45000);
  shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
  await wait(async () => (await state()).ready, 'ready');
}
async function quit() { try { await browser?.close(); } catch {} app?.kill(); await delay(1800); }

(async () => {
  try {
    await new Promise(r => server.listen(0, '127.0.0.1', r));
    base = `http://127.0.0.1:${server.address().port}`;
    await fs.mkdir(profile, { recursive: true });
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ uiLanguage: 'pl', setupComplete: true, theme: 'dark', searchSuggest: false, animations: false, startupAnimation: false }));
    await launch(9330);

    const f = await wait(async () => { try { return await frame(); } catch { return false; } }, 'frame hits');
    assert.equal(win('visible', f.hwnd), 'True', 'the native frame window is shown');
    for (const name of ['NewTab', 'Back', 'Forward', 'Reload', 'Address', 'Menu', 'Min', 'Max', 'CloseWindow']) assert.ok(f.hits.some(h => h.hit === name), 'missing ' + name);
    ok('the native frame is shown with tabs, navigation, address bar and window buttons');

    // typing an address and pressing Enter navigates the active tab
    win('enter', f.edit, ['-Text', `${base}/one`]);
    await wait(async () => (await active())?.url === `${base}/one`, 'navigate one');
    await wait(async () => win('text', f.edit).includes('/one'), 'address shows /one');
    win('enter', f.edit, ['-Text', `${base}/two`]);
    await wait(async () => (await active())?.url === `${base}/two`, 'navigate two');
    ok('typing an address in the native address bar and pressing Enter opens the page');

    await wait(async () => (await state()).canGoBack, 'can go back');
    // the frame may still be drawing a disabled Back for a moment: click again while nothing happened
    await wait(async () => {
      const u = (await active())?.url;
      if (u === `${base}/one`) return true;
      if (u === `${base}/two`) await click('Back');
      await delay(400);
      return (await active())?.url === `${base}/one`;
    }, 'back');
    await click('Forward');
    await wait(async () => (await active())?.url === `${base}/two`, 'forward');
    ok('back and forward buttons move through history');

    // right click on Back lists earlier pages in a native menu
    await click('Back', 'rclick');
    const nav = await wait(async () => { const m = await menu(); return m && m.kind === 'nav' && m; }, 'back list');
    assert.ok(nav.rows.some(r => r.label === 'Strona pierwsza'), nav.rows.map(r => r.label).join(' | '));
    assert.ok(nav.rows.some(r => r.label === 'Pokaż pełną historię'));
    assert.ok(!(await state()).appPanel, 'no web history panel');
    await pick('Strona pierwsza');
    await wait(async () => (await active())?.url === `${base}/one`, 'the list goes back');
    await click('Forward');
    await wait(async () => (await active())?.url === `${base}/two`, 'forward again');
    ok('right click on Back opens a native list of earlier pages');

    // the home button opens the home page
    await act('preferences', { homePage: `${base}/one` });
    await click('Home');
    await wait(async () => (await active())?.url === `${base}/one`, 'home page');
    assert.ok(!(await frame()).hits.some(h => h.hit === 'StoreInstall'), 'no store button on ordinary pages');
    await act('back');
    await wait(async () => (await active())?.url === `${base}/two`, 'back from home');
    ok('the home button opens the home page');

    // address bar suggestions are a native list; typing stays in the address bar
    win('type', f.edit, ['-Text', 'Strona']);
    let list = await wait(async () => { const l = await suggest(); return l && l.rows.some(r => r.title === 'Strona pierwsza') && l; }, 'suggestions');
    assert.ok(!(await state()).appPanel, 'no web suggestion panel');
    win('key', f.edit, ['-X', '40']);
    await wait(async () => (await suggest())?.selected === 0, 'arrow down selects the first row');
    list = await suggest();
    const row = list.rows.find(r => r.title === 'Strona pierwsza');
    win('click', list.hwnd, ['-X', String(Math.round(row.x)), '-Y', String(Math.round(row.y))]);
    await wait(async () => (await active())?.url === `${base}/one`, 'a click on a suggestion opens it');
    await wait(async () => !(await suggest()), 'the list closes after a pick');
    win('type', f.edit, ['-Text', 'Strona d']);
    await wait(async () => { const l = await suggest(); return l && l.rows.some(r => r.title === 'Strona druga'); }, 'suggestions again');
    win('key', f.edit, ['-X', '27']);
    await wait(async () => !(await suggest()), 'Esc closes the list');
    assert.equal(win('text', f.edit).includes('/one'), true, 'Esc restores the address');
    ok('address bar suggestions are a native list: arrows, click and Esc work');

    await act('navigate', `${base}/two`);
    await wait(async () => (await active())?.url === `${base}/two`, 'back on two');
    const first = (await state()).activeId;
    await click('NewTab');
    const second = await wait(async () => { const s = await state(); return s.tabs.length === 2 && s.activeId !== first && s.activeId; }, 'new tab');
    assert.equal(win('text', f.edit), '', 'a new tab has an empty address');
    await click(`Tab(${first})`);
    await wait(async () => (await state()).activeId === first, 'select first');
    await click(`Close(${second})`);
    await wait(async () => { const s = await state(); return s.tabs.length === 1 && s.activeId === first; }, 'close second');
    ok('new tab, switching tabs and closing a tab work from the native tab strip');

    await click('Max');
    await wait(async () => (await state()).maximized === true, 'maximized');
    await click('Max');
    await wait(async () => (await state()).maximized === false, 'restored');
    ok('the maximize button maximizes and restores the window');

    // the main menu is a native window, not a web panel
    await click('Menu');
    const opened = await wait(menu, 'main menu');
    assert.equal(opened.kind, 'main');
    for (const label of ['Nowa karta', 'Historia', 'Ustawienia', 'Zakończ']) assert.ok(opened.rows.some(r => r.label === label), label);
    assert.ok(!(await state()).appPanel, 'no web menu panel');
    const before = (await state()).tabs.length;
    await pick('Nowa karta');
    await wait(async () => (await state()).tabs.length === before + 1, 'menu opens a new tab');
    await delay(450); // a click right after the menu closes is ignored on purpose
    await click('Menu');
    await wait(menu, 'menu again');
    await click('Menu');
    await wait(async () => !(await menu()), 'the menu button closes the menu');
    await click('Menu');
    const again = await wait(menu, 'menu for Esc');
    win('key', again.hwnd, ['-X', '27']);
    await wait(async () => !(await menu()), 'Esc closes the menu');
    ok('the native main menu opens, runs an entry, and closes with its button and Esc');

    const s1 = await state();
    const victim = s1.activeId;
    await click(`Tab(${victim})`, 'rclick');
    const tm = await wait(async () => { const m = await menu(); return m && m.kind === 'tab' && m; }, 'tab menu');
    assert.ok(tm.rows.some(r => r.label === 'Duplikuj kartę'));
    await pick('Zamknij kartę');
    await wait(async () => { const s = await state(); return s.tabs.length === s1.tabs.length - 1 && !s.tabs.some(t => t.id === victim); }, 'tab menu closes the tab');
    ok('the native tab menu runs commands on the right tab');

    // hovering a tab shows a native card with its title, picture and usage
    const hovered = (await state()).activeId;
    // (posted mouse moves cannot hover: Windows reports the real cursor as outside
    // the window, so the test sends the frame's hover action itself)
    const tr = (await frame()).hits.find(h => h.hit === `Tab(${hovered})`);
    await act('tab-preview', { id: hovered, x: tr.x, y: tr.y + tr.h + 6 });
    const pc = await wait(async () => { const c = await card(); return c && c.kind === 'preview' && c; }, 'tab preview card');
    assert.ok(pc.blocks.some(b => b.kind === 'text' && b.label === 'Strona druga'), pc.blocks.map(b => b.label).join(' | '));
    assert.ok(pc.blocks.some(b => b.kind === 'image'));
    await wait(async () => (await card())?.blocks.some(b => b.kind === 'stats' && /Pamięć: \d+ MB/.test(b.label)), 'memory use on the card');
    assert.ok(!(await state()).appPanel, 'no web preview panel');
    await act('tab-preview-hide');
    await wait(async () => !(await card()), 'the card hides when the mouse leaves');
    ok('the tab hover preview is a native card');

    // the protection popup is native: live switches and the page grade
    await click('Protection');
    let pr = await wait(async () => { const c = await card(); return c && c.kind === 'protection' && c; }, 'protection card');
    assert.ok(pr.blocks.some(b => b.kind === 'heading' && b.label.includes('127.0.0.1')), pr.blocks.map(b => b.label).join(' | '));
    assert.equal(pr.blocks.find(b => b.label === 'Blokowanie trackerów').on, true);
    await press(pr, 'Blokowanie trackerów');
    await wait(async () => (await state()).preferences.blockTrackers === false, 'trackers switch turns blocking off');
    await wait(async () => (await card())?.blocks.find(b => b.label === 'Blokowanie trackerów')?.on === false, 'the switch follows');
    pr = await card();
    await press(pr, 'Blokowanie trackerów');
    await wait(async () => (await state()).preferences.blockTrackers === true, 'and back on');
    pr = await card();
    await press(pr, 'Odśwież stronę');
    await wait(async () => !(await card()), 'reload closes the popup');
    await click('Protection');
    await wait(card, 'protection again');
    await click('Protection');
    await wait(async () => !(await card()), 'the shield button closes it');
    ok('the protection popup is native: switches change blocking live, reload and the shield close it');

    // the extensions menu is native (no extensions are installed in tests)
    await click('Extensions');
    let ex = await wait(async () => { const c = await card(); return c && c.kind === 'extensions' && c; }, 'extensions card');
    assert.ok(ex.blocks.some(b => b.kind === 'heading' && b.label.includes('Rozszerzenia')), ex.blocks.map(b => b.label).join(' | '));
    assert.ok(ex.blocks.some(b => b.label === 'Dodatki do Twojego Orbit'));
    assert.ok(!(await state()).appPanel, 'no web extensions panel');
    await click('Extensions');
    await wait(async () => !(await card()), 'the puzzle button closes it');
    await new Promise(r => setTimeout(r, 450));
    await click('Extensions');
    ex = await wait(async () => { const c = await card(); return c && c.kind === 'extensions' && c; }, 'extensions card again');
    await press(ex, 'Dodaj rozszerzenie');
    await wait(async () => !(await card()), 'the button closes the card');
    await wait(() => routeOpen('extensions'), 'extensions page opens');
    await act('app-close');
    ok('the extensions menu is native: empty state, toggle, add button opens the extensions page');

    // the lock opens native site information with permission choices
    await click('Status');
    let si = await wait(async () => { const c = await card(); return c && c.kind === 'site' && c; }, 'site card');
    assert.ok(si.blocks.some(b => b.kind === 'heading' && b.label.startsWith('127.0.0.1')), si.blocks.map(b => b.label).join(' | '));
    assert.equal(si.blocks.filter(b => b.kind === 'choice').length, 7);
    const choose = async (label, k) => { const c = await card(); const b = c.blocks.find(b => b.label === label); win('up', c.hwnd, ['-X', String(Math.round(b.segX[k])), '-Y', String(Math.round(b.y))]); };
    await wait(async () => (await card())?.blocks.find(b => b.label === 'Powiadomienia')?.selected === 0, 'notifications start at ask');
    await choose('Powiadomienia', 2);
    await wait(async () => (await card())?.blocks.find(b => b.label === 'Powiadomienia')?.selected === 2, 'notifications blocked');
    await choose('Powiadomienia', 0);
    await wait(async () => (await card())?.blocks.find(b => b.label === 'Powiadomienia')?.selected === 0, 'and back to ask');
    assert.ok(!(await state()).appPanel, 'no web site panel');
    await click('Status');
    await wait(async () => !(await card()), 'the lock closes it');
    ok('the lock opens native site information; permission choices apply');

    // the QR code is drawn natively
    await delay(450);
    await click('Qr');
    const qc = await wait(async () => { const c = await card(); return c && c.kind === 'qr' && c; }, 'qr card');
    assert.ok(qc.blocks.some(b => b.kind === 'qr' && Number(b.label) >= 21), qc.blocks.map(b => b.label).join(' | '));
    assert.ok(qc.blocks.some(b => b.kind === 'text' && b.label.startsWith('127.0.0.1')));
    await click('Qr');
    await wait(async () => !(await card()), 'the QR button closes it');
    ok('the page QR code is a native card');

    // the profile button opens a native profile menu
    await click('Profile');
    const pm = await wait(async () => { const m = await menu(); return m && m.kind === 'profile' && m; }, 'profile menu');
    assert.ok(pm.rows.some(r => r.label.endsWith('· Ten profil')), pm.rows.map(r => r.label).join(' | '));
    assert.ok(pm.rows.some(r => r.label === 'Utwórz profil'));
    assert.ok(!(await state()).appPanel, 'no web profile panel');
    await pick('Zarządzaj profilami');
    await wait(() => routeOpen('profiles'), 'the profiles page opens');
    await act('app-close');
    ok('the profile button opens a native profile menu');

    // tab groups: chip, colored tabs, collapsing and the "+N" list
    {
      let s = await state();
      if (s.tabs.length < 2) { await click('NewTab'); await wait(async () => (await state()).tabs.length >= 2, 'second tab'); s = await state(); }
      const [a, b] = s.tabs.slice(0, 2).map(t => t.id);
      await act('group-open', { tabId: a });
      await act('group-save', { name: 'Praca', color: 'rose' });
      const gid = await wait(async () => (await state()).tabs.find(t => t.id === a)?.group, 'group created');
      await act('group-assign', { id: gid, tabId: b });
      await act('select-tab', a);
      await wait(async () => (await frame()).hits.some(h => h.hit === `Group(${gid})`), 'group chip in the strip');
      const groupState = async () => (await state()).tools?.groups?.find(g => g.id === gid);
      await click(`Group(${gid})`);
      await wait(async () => (await groupState())?.collapsed === true, 'the chip collapses the group');
      await wait(async () => { const f = await frame(); return f.hits.some(h => h.hit === `GroupMore(${gid})`) && !f.hits.some(h => h.hit === `Tab(${b})`); }, 'the other tab hides behind +1');
      await click(`GroupMore(${gid})`);
      const gm = await wait(async () => { const m = await menu(); return m && m.kind === 'group' && m; }, 'group list');
      assert.ok(gm.rows.some(r => r.label === 'Rozwiń grupę') && gm.rows.some(r => r.label === 'Edytuj'), gm.rows.map(r => r.label).join(' | '));
      assert.ok(!(await state()).appPanel, 'no web group list');
      await pick('Rozwiń grupę');
      await wait(async () => (await groupState())?.collapsed === false, 'the list expands the group');
      await wait(async () => (await frame()).hits.some(h => h.hit === `Tab(${b})`), 'both tabs are back');
      await act('group-remove', gid);
      await wait(async () => !(await frame()).hits.some(h => h.hit === `Group(${gid})`), 'the chip goes away');
    }
    ok('tab groups show in the native strip: chip, collapse, +N list and expand');

    // native tab search: filter, Enter switches, the x closes a tab, Esc closes the search
    {
      const search = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'search30.json'), 'utf8')); } catch { return null; } };
      const before = (await state()).tabs.length;
      await act('new-tab');
      await wait(async () => (await state()).tabs.length === before + 1, 'a new tab to search from');
      await delay(450);
      await click('TabSearch');
      let ts = await wait(search, 'tab search');
      assert.equal(ts.count, before + 1);
      assert.ok(ts.rows.some(r => r.current), 'the current tab is listed');
      assert.ok(!(await state()).appPanel, 'no web tab search');
      win('type', ts.edit, ['-Text', 'druga']);
      ts = await wait(async () => { const s = await search(); return s && s.rows.length >= 1 && s.rows.every(r => /druga/i.test(r.title)) && s; }, 'filtered rows');
      win('key', ts.edit, ['-X', '13']);
      await wait(async () => !(await search()), 'Enter closes the search');
      await wait(async () => (await active())?.url === `${base}/two`, 'Enter switches to the tab');
      await delay(450);
      await click('TabSearch');
      ts = await wait(search, 'tab search again');
      win('type', ts.edit, ['-Text', 'zzzz-nic']);
      await wait(async () => (await search())?.rows.length === 0, 'no rows for a missing word');
      win('type', ts.edit, ['-Text', '']);
      ts = await wait(async () => { const s = await search(); return s && s.rows.length === before + 1 && s; }, 'all rows again');
      const fresh = ts.rows.find(r => r.title === 'Nowa karta');
      assert.ok(fresh, ts.rows.map(r => r.title).join(' | '));
      win('up', ts.hwnd, ['-X', String(Math.round(fresh.closeX)), '-Y', String(Math.round(fresh.y))]);
      await wait(async () => (await state()).tabs.length === before, 'the x closes the tab');
      await wait(async () => (await search())?.count === before, 'the list follows');
      win('key', ts.edit, ['-X', '27']);
      await wait(async () => !(await search()), 'Esc closes the search');
    }
    ok('tab search is native: filter, Enter, close a tab, Esc');

    // native bookmark editor: name, folder list, the setting, save, validation, Esc, delete
    {
      const bm = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'bookmark30.json'), 'utf8')); } catch { return null; } };
      const at = (b, [x, y]) => win('up', b.hwnd, ['-X', String(Math.round(x)), '-Y', String(Math.round(y))]);
      const url = `${base}/two`;
      const saved = async () => (await state()).bookmarks.find(b => b.url === url);
      await act('preferences', { bookmarkDialog: true });
      await delay(450);
      await click('Star');
      let b = await wait(bm, 'bookmark editor');
      assert.equal(b.existing, false);
      assert.ok(!(await state()).appPanel, 'no web bookmark editor');
      assert.equal(win('text', b.folder), 'Pasek zakładek');
      assert.ok(win('text', b.title).length > 0, 'the page title is filled in');
      win('type', b.title, ['-Text', 'Moja zakładka']);
      at(b, b.hits.chevron);
      b = await wait(async () => { const x = await bm(); return x?.rows.length >= 2 && x; }, 'folder list');
      const other = b.rows.find(r => r.name === 'Pozostałe zakładki');
      assert.ok(other, b.rows.map(r => r.name).join(' | '));
      win('up', b.hwnd, ['-X', String(Math.round(other.x)), '-Y', String(Math.round(other.y))]);
      b = await wait(async () => { const x = await bm(); return x && !x.listOpen && x; }, 'the list closes on a pick');
      assert.equal(win('text', b.folder), 'Pozostałe zakładki');
      at(b, b.hits.toggle);
      b = await wait(async () => { const x = await bm(); return x && x.showDialog === false && x; }, 'the setting switches');
      at(b, b.hits.save);
      await wait(async () => !(await bm()), 'Save closes the editor');
      const row = await wait(saved, 'bookmark saved');
      assert.equal(row.title, 'Moja zakładka');
      assert.equal(row.folder, 'Pozostałe zakładki');
      assert.equal((await state()).preferences.bookmarkDialog, false);
      // an existing bookmark always opens the editor; an empty name is refused; Esc keeps it unchanged
      await delay(450);
      await click('Star');
      b = await wait(bm, 'editor for an existing bookmark');
      assert.equal(b.existing, true);
      assert.equal(win('text', b.title), 'Moja zakładka');
      win('type', b.title, ['-Text', '']);
      at(b, b.hits.save);
      b = await wait(async () => { const x = await bm(); return x?.error && x; }, 'an empty name is marked');
      win('key', b.title, ['-X', '27']);
      await wait(async () => !(await bm()), 'Esc closes the editor');
      assert.equal((await saved()).title, 'Moja zakładka');
      await delay(450);
      await click('Star');
      b = await wait(bm, 'editor again');
      at(b, b.hits.delete);
      await wait(async () => !(await bm()), 'Delete closes the editor');
      await wait(async () => !(await saved()), 'the bookmark is removed');
      await act('preferences', { bookmarkDialog: true });
    }
    ok('bookmark editor is native: name, folder list, setting, save, empty name, Esc, delete');

    // native Downloads screen: empty state, close, live progress, cancel, saved file, clear
    {
      const dl = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'downloads30.json'), 'utf8')); } catch { return null; } };
      const at = (d, [x, y]) => win('up', d.hwnd, ['-X', String(Math.round(x)), '-Y', String(Math.round(y))]);
      await act('navigate', 'orbit://downloads');
      let d = await wait(dl, 'downloads screen');
      assert.equal(d.count, 0);
      assert.equal(d.clearEnabled, false);
      assert.ok(!(await state()).appPanel, 'no web downloads panel');
      at(d, d.hits.close);
      await wait(async () => !(await dl()), 'the x closes the screen');
      await act('navigate', `${base}/wolny.bin`);
      await wait(async () => (await state()).downloads.some(x => x.name === 'wolny.bin' && x.status === 'progressing'), 'slow download starts');
      await act('navigate', 'orbit://downloads');
      d = await wait(async () => { const x = await dl(); return x?.rows.some(r => r.status === 'progressing' && /Pobieranie/.test(r.subtitle)) && x; }, 'progress row');
      const slow = d.rows.find(r => r.name === 'wolny.bin');
      win('up', d.hwnd, ['-X', String(Math.round(slow.actionX)), '-Y', String(Math.round(slow.y))]);
      await wait(async () => (await dl())?.rows.find(r => r.name === 'wolny.bin')?.status !== 'progressing', 'the row button cancels');
      // going to an address closes the screen, like the web panel
      await act('navigate', `${base}/raport.txt`);
      await wait(async () => (await state()).downloads.some(x => x.name === 'raport.txt' && x.status === 'completed'), 'file saved');
      await act('navigate', 'orbit://downloads');
      d = await wait(async () => { const x = await dl(); return x?.rows.some(r => r.name === 'raport.txt' && r.status === 'completed') && x; }, 'saved file row');
      assert.match(d.rows.find(r => r.name === 'raport.txt').subtitle, /^Zapisano · 2 KB \/ 2 KB · 127\.0\.0\.1$/);
      assert.ok(d.clearEnabled);
      at(d, d.hits.clear);
      await wait(async () => (await dl())?.count === 0, 'clear removes finished entries');
      await act('app-close');
      await wait(async () => !(await dl()), 'closing the app panel closes the screen');
    }
    ok('downloads screen is native: empty state, progress, cancel, saved file, clear');

    // the download shelf is native too, and the shell stays hidden behind it
    {
      const sh = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'shelf30.json'), 'utf8')); } catch { return null; } };
      await act('navigate', `${base}/raport.txt`);
      await wait(async () => (await state()).downloadShelf, 'shelf shown');
      let s = await wait(async () => { const x = await sh(); return x?.visible && x.items.some(i => /^reveal:raport.*.txt$/.test(i.label)) && x; }, 'native shelf with the file');
      assert.ok(s.items.some(i => i.label === 'downloads') && s.items.some(i => i.label === 'close'));
      await wait(async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'shell30.json'), 'utf8')).visible === false; } catch { return false; } }, 'shell hidden with the shelf');
      if (process.env.SHOT_DIR) spawnSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(process.env.SHOT_DIR, 'pw.ps1'), '-Hwnd', String(s.hwnd), '-Out', path.join(process.env.SHOT_DIR, 'shelf.png')]);
      const close = s.items.find(i => i.label === 'close');
      win('up', s.hwnd, ['-X', String(Math.round(close.at[0])), '-Y', String(Math.round(close.at[1]))]);
      await wait(async () => !(await state()).downloadShelf, 'the x hides the shelf');
      await wait(async () => !(await sh())?.visible, 'shelf window hidden');
    }
    ok('the download shelf is native: file, Downloads button, close');

    // native History drawer: days, search, open a visit, remove one, clear with confirmation, Esc
    {
      const hs = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'history30.json'), 'utf8')); } catch { return null; } };
      const at = (h, [x, y]) => win('up', h.hwnd, ['-X', String(Math.round(x)), '-Y', String(Math.round(y))]);
      await wait(async () => (await state()).history.some(v => v.url === `${base}/two`), 'visits in the history');
      await act('navigate', 'orbit://history');
      let h = await wait(hs, 'history drawer');
      assert.ok(!(await state()).appPanel, 'no web history drawer');
      assert.equal(h.count, (await state()).history.length);
      assert.equal(h.items[0].kind, 'day');
      assert.match(h.items[0].text, /20\d\d/);
      win('type', h.edit, ['-Text', 'druga']);
      h = await wait(async () => { const x = await hs(); const v = x?.items.filter(i => i.kind === 'visit'); return v?.length && v.every(i => /druga/i.test(i.title)) && x; }, 'filtered visits');
      win('type', h.edit, ['-Text', 'zzzz-nic']);
      await wait(async () => (await hs())?.shown === 0, 'no visits for a missing word');
      win('type', h.edit, ['-Text', '']);
      h = await wait(async () => { const x = await hs(); return x?.shown === x?.count && x; }, 'all visits again');
      await act('navigate', `${base}/one`);
      await wait(async () => !(await hs()), 'going to a page closes the drawer');
      await act('navigate', 'orbit://history');
      h = await wait(hs, 'drawer again');
      await delay(300); h = await hs();
      const two = h.items.find(i => i.kind === 'visit' && i.url === `${base}/two`);
      assert.ok(two, h.items.map(i => i.url || i.text).join(' | '));
      win('up', h.hwnd, ['-X', String(Math.round(two.x)), '-Y', String(Math.round(two.y))]);
      await wait(async () => (await active())?.url === `${base}/two`, 'a click opens the visit');
      await wait(async () => !(await hs()), 'and closes the drawer');
      await act('navigate', 'orbit://history');
      h = await wait(hs, 'drawer for removing');
      await delay(300); h = await hs();
      const before = h.count, first = h.items.find(i => i.kind === 'visit');
      win('up', h.hwnd, ['-X', String(Math.round(first.removeX)), '-Y', String(Math.round(first.y))]);
      await wait(async () => (await hs())?.count === before - 1, 'the x removes one visit');
      assert.ok(!(await state()).history.some(v => v.id === first.id));
      at(h, h.hits.clear);
      h = await wait(async () => { const x = await hs(); return x?.confirm && x; }, 'clear asks first');
      at(h, h.hits.cancel);
      h = await wait(async () => { const x = await hs(); return x && !x.confirm && x; }, 'cancel keeps the history');
      assert.equal(h.count, before - 1);
      at(h, h.hits.clear);
      h = await wait(async () => { const x = await hs(); return x?.confirm && x; }, 'confirmation again');
      at(h, h.hits.accept);
      await wait(async () => (await hs())?.count === 0, 'accept clears the history');
      assert.equal((await state()).history.length, 0);
      win('key', (await hs()).edit, ['-X', '27']);
      await wait(async () => !(await hs()), 'Esc closes the drawer');
    }
    ok('history drawer is native: days, search, open, remove, clear with confirmation, Esc');

    // native Bookmarks drawer: folders fold, search, export, remove, open, Esc
    {
      const bs = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'bookmarks30.json'), 'utf8')); } catch { return null; } };
      const at = (b, [x, y]) => win('up', b.hwnd, ['-X', String(Math.round(x)), '-Y', String(Math.round(y))]);
      const hitItem = (b, it) => win('up', b.hwnd, ['-X', String(Math.round(it.x)), '-Y', String(Math.round(it.y))]);
      await act('navigate', `${base}/one`);
      await wait(async () => (await active())?.title === 'Strona pierwsza', 'page one');
      await act('preferences', { bookmarkDialog: true });
      await act('bookmark');
      await act('bookmark-save', { title: 'Strona pierwsza', folder: 'Praca' });
      await act('navigate', `${base}/two`);
      await wait(async () => (await active())?.title === 'Strona druga', 'page two');
      await act('preferences', { bookmarkDialog: false });
      await act('bookmark');
      await wait(async () => (await state()).bookmarks.length === 2, 'two bookmarks');
      await act('navigate', 'orbit://bookmarks');
      let b = await wait(bs, 'bookmarks drawer');
      assert.ok(!(await state()).appPanel, 'no web bookmarks drawer');
      assert.equal(b.count, 2);
      const folders = b.items.filter(i => i.kind === 'folder').map(i => i.name);
      assert.deepEqual(folders, ['Praca', 'Pasek zakładek']);
      let praca = b.items.find(i => i.kind === 'folder' && i.name === 'Praca');
      hitItem(b, praca);
      b = await wait(async () => { const x = await bs(); return x?.items.find(i => i.name === 'Praca')?.open === false && x; }, 'a click folds the folder');
      assert.equal(b.shown, 1);
      hitItem(b, b.items.find(i => i.name === 'Praca'));
      b = await wait(async () => { const x = await bs(); return x?.shown === 2 && x; }, 'and unfolds it');
      win('type', b.edit, ['-Text', 'druga']);
      b = await wait(async () => { const x = await bs(); return x?.shown === 1 && x.items.some(i => i.title === 'Strona druga') && x; }, 'search keeps matches');
      win('type', b.edit, ['-Text', '']);
      b = await wait(async () => { const x = await bs(); return x?.shown === 2 && x; }, 'all again');
      at(b, b.hits.export);
      await wait(async () => { try { return (await fs.readFile(path.join(profile, 'pobrane', 'Orbit-bookmarks.html'), 'utf8')).includes('Strona pierwsza'); } catch { return false; } }, 'export writes the HTML file');
      const bar = b.items.find(i => i.kind === 'mark' && i.title === 'Strona druga');
      win('up', b.hwnd, ['-X', String(Math.round(bar.removeX)), '-Y', String(Math.round(bar.y))]);
      b = await wait(async () => { const x = await bs(); return x?.count === 1 && x; }, 'the bin removes the bookmark');
      assert.ok(!(await state()).bookmarks.some(x => x.url === `${base}/two`));
      hitItem(b, b.items.find(i => i.kind === 'mark'));
      await wait(async () => (await active())?.url === `${base}/one`, 'a click opens the bookmark');
      await wait(async () => !(await bs()), 'and closes the drawer');
      await act('navigate', 'orbit://bookmarks');
      b = await wait(bs, 'drawer again');
      win('key', b.edit, ['-X', '27']);
      await wait(async () => !(await bs()), 'Esc closes the drawer');
      await act('preferences', { bookmarkDialog: true });
      await act('navigate', `${base}/two`);
      await wait(async () => (await active())?.url === `${base}/two`, 'back on page two');
    }
    ok('bookmarks drawer is native: folders fold, search, export, remove, open, Esc');

    // native Settings: sections, switches, lists, text fields, confirmation, web fallback
    {
      const ss = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'settings30.json'), 'utf8')); } catch { return null; } };
      const at = (s, [x, y]) => win('up', s.hwnd, ['-X', String(Math.round(x)), '-Y', String(Math.round(y))]);
      const row = (s, id) => { const r = s.rows.find(r => r.id === id); assert.ok(r, id + ' in ' + s.rows.map(r => r.id).join(' ')); return r; };
      const section = async id => { const s = await ss(); at(s, s.nav.find(n => n.id === id).at); return wait(async () => { const x = await ss(); return x?.category === id && x; }, 'section ' + id); };
      const prefs = async () => (await state()).preferences;
      await act('navigate', 'orbit://settings#privacy');
      let s = await wait(async () => { const x = await ss(); return x?.category === 'privacy' && x; }, 'settings open at the section');
      assert.ok(!(await state()).appPanel, 'no web settings page');
      assert.equal(s.nav.length, 13);
      s = await section('browsing');
      const previews = (await prefs()).linkPreviews;
      assert.equal(row(s, 'linkPreviews').value, previews);
      at(s, row(s, 'linkPreviews').at);
      await wait(async () => (await prefs()).linkPreviews === !previews, 'a switch changes the preference');
      s = await wait(async () => { const x = await ss(); return x?.rows.find(r => r.id === 'linkPreviews').value === !previews && x; }, 'and the switch follows');
      at(s, row(s, 'searchEngine').at);
      s = await wait(async () => { const x = await ss(); return x?.menu && x; }, 'the list opens');
      at(s, s.menu.find(m => m.value === 'bing').at);
      await wait(async () => (await prefs()).searchEngine === 'bing', 'an entry picks the search engine');
      s = await wait(async () => { const x = await ss(); return x && !x.menu && x; }, 'and the list closes');
      assert.ok(!s.rows.some(r => r.id === 'customSearch'), 'custom address only for the own engine');
      s = await section('tabs-settings');
      at(s, row(s, 'zoom').at);
      s = await wait(async () => { const x = await ss(); return x?.menu && x; }, 'zoom list');
      at(s, s.menu.find(m => m.value === '125').at);
      await wait(async () => (await prefs()).zoom === 125, 'zoom saved as a number');
      s = await section('memory20');
      at(s, row(s, 'autoMinutes').at);
      s = await wait(async () => { const x = await ss(); return x?.menu && x; }, 'sleep list');
      at(s, s.menu.find(m => m.value === '15').at);
      await wait(async () => (await state()).x20.memory.autoMinutes === 15, 'memory setting saved');
      s = await section('general');
      at(s, row(s, 'homePage').field);
      s = await wait(async () => { const x = await ss(); return x?.editing === 'homePage' && x; }, 'the field takes typing');
      win('type', s.edit, ['-Text', 'zły adres']);
      win('key', s.edit, ['-X', '13']);
      s = await wait(async () => { const x = await ss(); return x?.error && x; }, 'a bad address is refused');
      win('type', s.edit, ['-Text', 'example.com/start']);
      at(s, row(s, 'homePage').save);
      await wait(async () => (await prefs()).homePage === 'https://example.com/start', 'Save keeps the home page');
      s = await wait(async () => { const x = await ss(); return x && !x.editing && !x.error && x; }, 'and ends typing');
      s = await section('privacy');
      at(s, row(s, 'historyClear').at);
      s = await wait(async () => { const x = await ss(); return x?.confirm && x; }, 'clearing asks first');
      at(s, s.hits.cancel);
      s = await wait(async () => { const x = await ss(); return x && !x.confirm && x; }, 'cancel');
      at(s, row(s, 'clearData').at);
      await wait(async () => (await state()).appPanel?.route === 'settings', 'rich sections open the web settings');
      await wait(async () => !(await ss()), 'and the native page gives way');
      await act('app-close');
      await act('navigate', 'orbit://settings');
      s = await wait(ss, 'settings again');
      at(s, s.hits.close);
      await wait(async () => !(await ss()), 'the x closes settings');
      await act('preferences', { linkPreviews: previews, searchEngine: 'duckduckgo', zoom: 100, homePage: 'orbit://newtab' });
      await act('memory-settings', { autoMinutes: 0 });
    }
    ok('settings are native: sections, switches, lists, fields, confirmation, web fallback');

    // native new tab: search, shortcuts (add, check, move, remove, open), tips, widgets, stepping aside
    {
      const ns = async () => { try { return JSON.parse(await fs.readFile(path.join(profile, 'newtab30.json'), 'utf8')); } catch { return null; } };
      const at = (n, [x, y], op = 'up') => win(op, n.hwnd, ['-X', String(Math.round(x)), '-Y', String(Math.round(y))]);
      const prefs = async () => (await state()).preferences;
      const ids = async () => (await prefs()).startShortcuts.map(s => s.id);
      const old = await prefs();
      await act('preferences', { startShortcuts: [{ id: 'one', title: 'Pierwsza', url: `${base}/one` }, { id: 'other', title: 'Inna', url: `${base}/other` }], showTips: true, dismissedTips: [] });
      await act('new-tab');
      let n = await wait(async () => { const x = await ns(); return x?.visible && x.tiles.length === 2 && x; }, 'the new tab is native');
      assert.equal(win('visible', n.hwnd), 'True');
      assert.deepEqual(n.tiles.map(t => t.title), ['Pierwsza', 'Inna']);
      assert.ok(n.date.length > 5, 'the date is shown');
      win('enter', n.search, ['-Text', `${base}/two`]);
      await wait(async () => (await active())?.url === `${base}/two`, 'Enter in the search field opens the address');
      await wait(async () => (await ns())?.visible === false, 'and the page steps aside');
      assert.notEqual(win('visible', n.hwnd), 'True');

      await act('new-tab');
      n = await wait(async () => { const x = await ns(); return x?.visible && x; }, 'new tab again');
      at(n, n.hits.add);
      n = await wait(async () => { const x = await ns(); return x?.overlay?.dialog && x; }, 'Add opens the dialog');
      win('type', n.titleEdit, ['-Text', 'Druga']);
      win('type', n.urlEdit, ['-Text', 'zły adres']);
      at(n, n.hits.save);
      n = await wait(async () => { const x = await ns(); return x?.overlay?.error && x; }, 'a bad address is refused');
      win('type', n.urlEdit, ['-Text', `${base}/two`]);
      at(n, n.hits.save);
      await wait(async () => (await prefs()).startShortcuts.some(s => s.title === 'Druga' && s.url === `${base}/two`), 'the shortcut is saved');
      n = await wait(async () => { const x = await ns(); return !x?.overlay && x.tiles.length === 3 && x; }, 'and shown');
      const added = n.tiles[2].id;
      at(n, n.tiles[2].at, 'rclick');
      n = await wait(async () => { const x = await ns(); return x?.overlay === 'menu' && x; }, 'right click opens the shortcut menu');
      at(n, n.hits.menu[1]);
      await wait(async () => (await ids())[1] === added, 'Move left');
      n = await wait(async () => { const x = await ns(); return x?.tiles[1]?.id === added && x; }, 'the tile moves');
      at(n, n.tiles[1].at, 'rclick');
      n = await wait(async () => { const x = await ns(); return x?.overlay === 'menu' && x; }, 'menu again');
      at(n, n.hits.menu[0]);
      n = await wait(async () => { const x = await ns(); return x?.overlay?.dialog && x; }, 'Edit opens the dialog');
      assert.equal(win('text', n.titleEdit), 'Druga');
      win('type', n.titleEdit, ['-Text', 'Druga strona']);
      win('key', n.titleEdit, ['-X', '13']);
      await wait(async () => (await prefs()).startShortcuts.find(s => s.id === added)?.title === 'Druga strona', 'Enter saves the edit');
      n = await wait(async () => { const x = await ns(); return !x?.overlay && x.tiles[1]?.title === 'Druga strona' && x; }, 'edited');
      at(n, n.tiles[1].at, 'rclick');
      n = await wait(async () => { const x = await ns(); return x?.overlay === 'menu' && x; }, 'menu once more');
      at(n, n.hits.menu[4]);
      await wait(async () => !(await ids()).includes(added), 'Remove');

      n = await wait(async () => { const x = await ns(); return x?.tips.length === 2 && x; }, 'two tips');
      at(n, n.tips.find(t => t.id === 'pin-taskbar').action);
      n = await wait(async () => { const x = await ns(); return x?.overlay === 'guide' && x; }, 'the pin guide opens');
      at(n, n.hits.ok);
      n = await wait(async () => { const x = await ns(); return !x?.overlay && x; }, 'Got it closes it');
      at(n, n.tips.find(t => t.id === 'default-browser').close);
      await wait(async () => (await prefs()).dismissedTips.includes('default-browser'), 'the x dismisses the tip');

      const items = (await state()).x27.widgets.items;
      await act('widgets27', { items: items.map(i => ({ ...i, on: i.id === 'clock' })) });
      n = await wait(async () => { const x = await ns(); return x?.widgets.length === 1 && x; }, 'the clock widget');
      const w0 = n.widgets[0];
      const to = w0.corner.endsWith('l') ? [n.size[0] - 80, n.size[1] - 140] : [80, n.size[1] - 140];
      const corner = w0.corner.endsWith('l') ? 'br' : 'bl';
      at(n, w0.at, 'down');
      at(n, [(w0.at[0] + to[0]) / 2, (w0.at[1] + to[1]) / 2], 'drag');
      at(n, to, 'drag');
      at(n, to);
      await wait(async () => (await state()).x27.widgets.items.find(i => i.id === 'clock')?.corner === corner, 'a dragged widget lands in the corner');

      await act('navigate', 'orbit://settings?web');
      await wait(async () => (await state()).appPanel?.route === 'settings', 'web settings');
      await wait(async () => (await ns())?.visible === false, 'the new tab gives way to Orbit pages');
      await act('app-close');
      n = await wait(async () => { const x = await ns(); return x?.visible && x; }, 'and comes back');
      at(n, n.tiles[0].at);
      await wait(async () => (await active())?.url === `${base}/one`, 'a tile opens its page');
      await act('widgets27', { items });
      await act('preferences', { startShortcuts: old.startShortcuts, dismissedTips: old.dismissedTips || [], showTips: old.showTips });
      await act('navigate', `${base}/two`);
      await wait(async () => (await active())?.url === `${base}/two`, 'back on page two');
    }
    ok('the new tab is native: search, shortcuts, menu, dialog, tips, widgets, stepping aside');

    await act('preferences', { uiLanguage: 'en' });
    await click('Menu');
    const en = await wait(menu, 'english menu');
    assert.ok(en.rows.some(r => r.label === 'Settings') && en.rows.some(r => r.label === 'New tab'), en.rows.map(r => r.label).join(' | '));
    win('key', en.hwnd, ['-X', '27']);
    await wait(async () => !(await menu()), 'closed');
    await act('preferences', { uiLanguage: 'pl' });
    ok('native menus follow the interface language');

    const readJson = async name => { try { return JSON.parse(await fs.readFile(path.join(profile, name), 'utf8')); } catch { return null; } };
    await act('pip-unavailable');
    const note = await wait(async () => { const n = await readJson('notice30.json'); return n?.text?.includes('Nie znaleziono filmu') && n; }, 'native notice');
    assert.equal(win('visible', note.hwnd), 'True');
    await wait(async () => win('visible', note.hwnd) !== 'True', 'notice hides by itself', 8000);
    ok('notices are drawn natively and hide after a few seconds');

    await act('app-close');
    await act('downloads-hide');
    await wait(async () => (await readJson('shell30.json'))?.low === true && (await readJson('shell30.json')).visible === false, 'shell rests').catch(async e => { const s = await state(); console.log('SHELL STATE', JSON.stringify({ shelf: s.downloadShelf, social: s.social.activeId, panel: s.appPanel, err: (await active())?.error, shell: await readJson('shell30.json') })); throw e; });
    ok('the shell WebView hides and keeps its memory low while it shows nothing');

    await act('navigate', `${base}/two`);
    await wait(async () => (await active())?.url === `${base}/two`, 'page two for the rail');
    const rail = await wait(() => readJson('rail30.json'), 'rail hits');
    const histItem = rail.items.find(i => i.tip === 'Historia');
    assert.ok(histItem && !histItem.selected, JSON.stringify(rail.items.map(i => i.tip)));
    win('click', rail.hwnd, ['-X', String(Math.round(histItem.at[0])), '-Y', String(Math.round(histItem.at[1]))]);
    await wait(async () => (await readJson('rail30.json'))?.items.find(i => i.tip === 'Historia')?.selected, 'history selected on the rail');
    assert.ok(!(await state()).appPanel, 'no web drawer for the rail');
    await act('app-close');
    ok('the native rail opens the native history');

    const bar = await wait(() => readJson('bar30.json'), 'bar hits');
    assert.ok(bar.items.some(i => i.label === 'all'), JSON.stringify(bar.items.map(i => i.label)));
    const link = bar.items.find(i => i.label === 'Strona druga');
    if (link) {
      await act('navigate', `${base}/one`);
      await wait(async () => (await active())?.url === `${base}/one`, 'page one before the bar');
      win('click', bar.hwnd, ['-X', String(Math.round(link.at[0])), '-Y', String(Math.round(link.at[1]))]);
      await wait(async () => (await active())?.url === `${base}/two`, 'bar link opens');
    }
    ok('the native bookmarks bar shows its items and opens links');

    // Orbit Known is a native drawer: welcome, page text, clear, close (no chat site is opened)
    {
      await act('navigate', `${base}/one`);
      await wait(async () => (await active())?.url === `${base}/one`, 'page one for Known');
      await act('known-open');
      let d = await wait(async () => { const x = await readJson('drawer30.json'); return x?.visible && x.kind === 'known' && x; }, 'native Known drawer');
      assert.ok(['welcome:chatgpt', 'chip:summary', 'attach', 'close', 'grip'].every(l => d.items.some(i => i.label === l)), JSON.stringify(d.items.map(i => i.label)));
      assert.equal((await readJson('shell30.json'))?.visible, false, 'the shell stays hidden behind the drawer');
      const at = (x, label) => { const i = x.items.find(i => i.label === label); win('up', x.hwnd, ['-X', String(Math.round(i.at[0])), '-Y', String(Math.round(i.at[1]))]); };
      at(d, 'attach');
      d = await wait(async () => { const x = await readJson('drawer30.json'); return x?.text.includes('Strona pierwsza') && x; }, 'page text in the review field');
      assert.ok(d.items.some(i => i.label === 'insert'));
      at(d, 'clear');
      await wait(async () => !(await state()).known.context, 'clear removes the page text');
      d = await wait(async () => { const x = await readJson('drawer30.json'); return !x.items.some(i => i.label === 'insert') && x; }, 'review field gone');
      at(d, 'close');
      await wait(async () => !(await state()).social.activeId, 'the x closes Known');
      await wait(async () => !(await readJson('drawer30.json'))?.visible, 'drawer hidden');
      await act('navigate', `${base}/two`);
      await wait(async () => (await active())?.url === `${base}/two`, 'back on page two');
    }
    ok('Orbit Known is a native drawer: welcome, page text, clear and close');

    // a page that cannot open gets Orbit's native error page; the developer tools get a native header
    {
      await act('navigate', 'http://127.0.0.1:1/');
      let p = await wait(async () => { const x = await readJson('page30.json'); return x?.route === 'error29' && x; }, 'native error page');
      assert.ok(p.buttons.some(b => b.label === 'Spróbuj ponownie') && p.buttons.some(b => b.label === 'Wróć na start'), JSON.stringify(p.buttons));
      assert.equal((await readJson('shell30.json'))?.visible, false, 'the shell stays hidden behind the error page');
      // the x leaves the error like "Wróć" and the page does not come back
      win('up', p.hwnd, ['-X', String(Math.round(p.hits.close[0])), '-Y', String(Math.round(p.hits.close[1]))]);
      await wait(async () => !(await active())?.error && (await readJson('page30.json'))?.route !== 'error29', 'the x leaves the error page');
      await delay(600);
      assert.notEqual((await readJson('page30.json'))?.route, 'error29', 'the error page stays closed');
      await act('navigate', `${base}/two`);
      await wait(async () => (await active())?.url === `${base}/two` && !(await active()).error, 'a good page replaces the error');
      await wait(async () => (await readJson('page30.json'))?.route !== 'error29', 'error page closed');
      await act('devtools');
      const d = await wait(async () => { const x = await readJson('devrail30.json'); return x?.visible && x.items.some(i => i.label === 'close') && x; }, 'native developer tools header');
      assert.equal(d.target, 'Strona druga');
      const close = d.items.find(i => i.label === 'close');
      win('up', d.hwnd, ['-X', String(Math.round(close.at[0])), '-Y', String(Math.round(close.at[1]))]);
      await wait(async () => !(await readJson('devrail30.json'))?.visible, 'the x closes the developer tools');
    }
    ok('error pages and the developer tools header are native');

    await act('preferences', { theme: 'light' });
    await delay(500);
    await click('Reload');
    await wait(async () => (await active())?.url === `${base}/two`, 'reload keeps the page');
    ok('the frame keeps working in the light theme');

    await act('preferences', { nativeFrame: false });
    await wait(async () => win('visible', f.hwnd) !== 'True', 'frame hidden');
    await wait(() => shell.evaluate(() => { const a = document.querySelector('#address'); return a && a.getBoundingClientRect().height > 0; }), 'web toolbar');
    await act('preferences', { nativeFrame: true });
    await wait(async () => { const g = await frame(); return win('visible', g.hwnd) === 'True'; }, 'frame back');
    ok('turning the native frame off brings back the web toolbar, and on again restores it');

    console.log(`frame30: ${passed} checks passed`);
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await quit();
    server.close();
  }
})();
