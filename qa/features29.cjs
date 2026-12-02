// E2E check for Orbit 0.28: Orbit's error pages (not found, refused, bad
// certificate), look-alike address warning, link previews, reading time,
// tab memory and CPU, masked e-mails, Orbit Wrapped, the hardware
// acceleration switch, Spotify in the sidebar and the verified repo.orbit.
// Fixtures only: local servers, host names mapped to 127.0.0.1, a local
// stand-in for mail.tm. repo.orbit opens the public GitHub page once.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, spawnSync } = require('node:child_process'), fs = require('node:fs/promises'), path = require('node:path'), http = require('node:http'), https = require('node:https'), assert = require('node:assert');
const project = path.resolve(__dirname, '..'), profile = path.join(project, 'work', `features29-${Date.now()}`);
let app, browser, shell, base, port, tlsPort;
const delay = ms => new Promise(r => setTimeout(r, ms));
const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
const state = () => act('state');
const panelOf = route => pages().find(p => p.url().startsWith('https://orbit.shell/panels/' + route + '?'));
const tabPage = test => pages().find(p => test(p.url()));
async function wait(fn, label, ms = 20000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(100); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
let passed = 0; const ok = name => { passed++; console.log('  ✓', name); };
const snap = async (pg, name) => { if (process.env.SHOTS29) await pg.screenshot({ path: path.join(project, 'work', `shot29-${name}.png`) }).catch(() => {}); };
const active = async () => { const s = await state(); return s.tabs.find(t => t.id === s.activeId); };

const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const html = (title, body, head = '') => `<!doctype html><html lang="pl"><head><meta charset="utf-8"><title>${title}</title>${head}</head><body style="font:17px/1.6 Georgia,serif;margin:40px;max-width:720px">${body}</body></html>`;
const para = i => `<p>Akapit ${i}. ` + 'Orbit przegląda gwiazdy, komety i planety, a każda podróż zaczyna się od jednego kroku w nieznane. '.repeat(4) + '</p>';
const mailbox = { accounts: [], messages: [] };
const server = http.createServer((q, r) => {
  const u = new URL(q.url, 'http://x');
  const send = (type, body, status = 200) => { r.writeHead(status, { 'Content-Type': type, 'Cache-Control': 'no-store' }); r.end(body); };
  let body = ''; q.on('data', c => body += c); q.on('end', () => {
    if (u.pathname === '/links') return send('text/html; charset=utf-8', html('Linki', '<h1>Linki</h1><p><a id="l1" href="/card" style="font-size:22px">Zobacz artykuł o kometach</a></p><p style="margin-top:400px">koniec</p>'));
    if (u.pathname === '/card') return send('text/html; charset=utf-8', html('Fallback', '<p>Treść</p>', '<meta property="og:title" content="Komety wracają"><meta property="og:description" content="Krótki opis artykułu o kometach."><meta property="og:image" content="/img.png"><meta property="og:site_name" content="Gazeta Orbit">'));
    if (u.pathname === '/img.png') return send('image/png', PNG);
    if (u.pathname === '/challenge') return send('text/html; charset=utf-8', html('Just a moment...', '<h1 id="cf">Checking your browser</h1>'), 403);
    if (u.pathname === '/gone') return send('text/html; charset=utf-8', html('Brak', '<h1 id="nf">Własna strona 404</h1>'), 404);
    if (u.pathname === '/article') return send('text/html; charset=utf-8', html('Długi artykuł', '<article><h1>Długa podróż</h1>' + Array.from({ length: 30 }, (_, i) => para(i)).join('') + '</article>'));
    if (u.pathname === '/signup') return send('text/html; charset=utf-8', html('Załóż konto', '<h1>Załóż konto</h1><form><label>E-mail <input id="email" type="email" name="email"></label><label>Hasło <input type="password" autocomplete="new-password"></label><button>Zarejestruj się</button></form>'));
    if (u.pathname === '/plain') return send('text/html; charset=utf-8', html('Zwykła strona', '<h1>Zwykła strona</h1><p>Bezpieczna strona testowa.</p>'));
    // a stand-in for mail.tm
    if (u.pathname === '/mail/domains') return send('application/json', JSON.stringify({ 'hydra:member': [{ domain: 'orbit29.test', isActive: true }] }));
    if (u.pathname === '/mail/accounts' && q.method === 'POST') { const a = JSON.parse(body); mailbox.accounts.push(a); return send('application/json', JSON.stringify({ id: 'acc1', address: a.address }), 201); }
    if (u.pathname === '/mail/token' && q.method === 'POST') return send('application/json', JSON.stringify({ token: 'tok29' }));
    if (u.pathname === '/mail/messages') { if (q.headers.authorization !== 'Bearer tok29') return send('application/json', '{}', 401); return send('application/json', JSON.stringify({ 'hydra:member': [{ id: 'm1', from: { address: 'hello@shop.test', name: 'Sklep' }, subject: 'Witaj w sklepie', intro: 'Dzięki', createdAt: '2026-11-29T10:00:00Z' }] })); }
    if (u.pathname === '/mail/messages/m1') return send('application/json', JSON.stringify({ id: 'm1', text: 'Dziękujemy za rejestrację.\nKod: 1234' }));
    send('text/plain', 'not found', 404);
  });
});

async function launch(cdp, extraArgs = '') {
  const rules = `MAP paypa1.com 127.0.0.1:${port},MAP sklep29.example 127.0.0.1:${port},MAP badcert29.example 127.0.0.1:${tlsPort},MAP missing29.example ~NOTFOUND`;
  app = spawn(path.join(project, 'target/release/Orbit.exe'), [], { cwd: profile, env: { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_FOCUS: '1', ORBIT_TEST_MAIL: `${base}/mail`, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${cdp} --remote-debugging-address=127.0.0.1 --mute-audio "--host-resolver-rules=${rules}" ${extraArgs}` }, stdio: 'ignore' });
  await wait(async () => { try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${cdp}`); return true; } catch { return false; } }, 'cdp', 45000);
  shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
  await wait(async () => (await state()).ready, 'ready');
}
async function quit() { try { await browser?.close(); } catch {} app?.kill(); await delay(1800); }
async function go(url, test) {
  await act('navigate', url);
  return wait(async () => { const t = await active(); return test(t) && t; }, 'navigate ' + url, 25000);
}
const drm = pg => pg.evaluate(async () => { const cfg = [{ initDataTypes: ['cenc'], videoCapabilities: [{ contentType: 'video/mp4; codecs="avc1.42E01E"' }] }]; try { await navigator.requestMediaKeySystemAccess('com.microsoft.playready.recommendation.3000', cfg); return true; } catch { return false; } });

(async () => {
  let tls;
  try {
    await new Promise(r => server.listen(0, '127.0.0.1', r));
    port = server.address().port; base = `http://127.0.0.1:${port}`;
    await fs.mkdir(profile, { recursive: true });
    // a self-signed certificate for the bad-certificate page
    const key = path.join(profile, 'k.pem'), crt = path.join(profile, 'c.pem');
    const made = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', crt, '-days', '2', '-subj', '/CN=badcert29.example'], { stdio: 'ignore' });
    if (made.status === 0) {
      tls = https.createServer({ key: await fs.readFile(key), cert: await fs.readFile(crt) }, (q, r) => { r.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }); r.end(html('Niezaufana', '<h1>Strona z własnym certyfikatem</h1>')); });
      await new Promise(r => tls.listen(0, '127.0.0.1', r)); tlsPort = tls.address().port;
    } else tlsPort = 9;
    // a week of local data for Orbit Wrapped
    const d = new Date(), key2 = x => `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, '0')}-${String(x.getDate()).padStart(2, '0')}`;
    const today = key2(d), yesterday = key2(new Date(d.getTime() - 86400000)), utc = new Date().toISOString().slice(0, 10);
    await fs.writeFile(path.join(profile, 'site-time.json'), JSON.stringify({ [today]: { 'youtube.com': 5400, 'github.com': 1800 }, [yesterday]: { 'youtube.com': 1200, 'wikipedia.org': 900 } }));
    await fs.writeFile(path.join(profile, 'protection-stats.json'), JSON.stringify({ days: { [utc]: [120, 300] }, domains: {} }));
    const now = Date.now();
    await fs.writeFile(path.join(profile, 'history.json'), JSON.stringify([
      { id: 'h1', url: 'https://github.com/a', title: 'A', visitedAt: now - 3600e3 },
      { id: 'h2', url: 'https://nowa-strona.example/', title: 'B', visitedAt: now - 7200e3 },
      { id: 'h3', url: 'https://github.com/old', title: 'C', visitedAt: now - 40 * 86400e3 },
    ]));
    await fs.writeFile(path.join(profile, 'preferences.json'), JSON.stringify({ nativeFrame: false, uiLanguage: 'pl', setupComplete: true, showBookmarks: false, theme: 'dark', searchSuggest: false, animations: false,
      socialShortcuts: [{ id: 'discord', name: 'Discord', url: 'https://discord.com/app', icon: 'discord' }, { id: 'whatsapp', name: 'WhatsApp', url: 'https://web.whatsapp.com/', icon: 'whatsapp' }] }));
    await launch(9691);

    /* ---------- Spotify joins the sidebar ---------- */
    const s0 = await state();
    assert.deepEqual(s0.preferences.socialShortcuts.map(s => s.id), ['discord', 'whatsapp', 'spotify']);
    await wait(() => shell.evaluate(() => document.querySelector('[data-social="spotify"] use')?.getAttribute('href') === '#i-spotify'), 'spotify button');
    const saved = JSON.parse(await fs.readFile(path.join(profile, 'preferences.json'), 'utf8'));
    assert.ok(saved.socialShortcuts.some(s => s.id === 'spotify' && s.url === 'https://open.spotify.com/'));
    ok('Spotify joins the sidebar once, next to the user\'s own shortcuts');

    /* ---------- error pages ---------- */
    await go('http://missing29.example/', t => !!t.error && t.url.includes('missing29'));
    let s = await state();
    assert.equal(s.x29.error.kind, 'dns');
    await wait(() => shell.evaluate(() => !document.querySelector('#error-page').hidden && document.querySelector('#error-title29').textContent === 'Nie można znaleźć tej strony' && /missing29\.example/.test(document.querySelector('#error-message').textContent) && document.querySelector('#error-code29').textContent === 'ERR_NAME_NOT_RESOLVED' && [...document.querySelectorAll('.e29-extra button')].some(b => b.textContent === 'Wyszukaj w sieci')), 'dns page');
    await snap(shell, 'error-dns');
    const closed = await new Promise(r => { const x = http.createServer(); x.listen(0, '127.0.0.1', () => { const n = x.address().port; x.close(() => r(n)); }); });
    await go(`http://127.0.0.1:${closed}/`, t => !!t.error && !t.loading && t.url.includes(String(closed)));
    s = await wait(async () => { const x = await state(); return ['refused', 'unreachable'].includes(x.x29.error?.kind) && x; }, 'refused kind');
    assert.ok(['refused', 'unreachable'].includes(s.x29.error.kind), JSON.stringify(s.x29.error));
    await wait(() => shell.evaluate(() => /Nie można połączyć się ze stroną/.test(document.querySelector('#error-title29').textContent) && !document.querySelector('#retry').hidden), 'refused page');
    ok('pages that cannot load explain why: not found, refused, with tips and the error code');

    // A server that answers with 403/404/503 sent a page (e.g. Cloudflare's check): show it.
    for (const [route, id] of [['challenge', 'cf'], ['gone', 'nf']]) {
      await go(`${base}/${route}`, t => t.url === `${base}/${route}` && !t.loading);
      await delay(600);
      const t = await active();
      assert.ok(!t.error, `${route}: ${JSON.stringify(t.error)}`);
      assert.ok(await shell.evaluate(() => document.querySelector('#error-page').hidden), `${route}: no Orbit error page`);
      const pg = await wait(() => tabPage(u => u.endsWith('/' + route)), route + ' tab');
      assert.ok(await pg.evaluate(i => !!document.getElementById(i), id));
    }
    ok("a server's own 403/404 page (e.g. Cloudflare's browser check) is shown, not Orbit's error page");

    if (tlsPort !== 9) {
      await go(`https://badcert29.example/`, t => !!t.error && t.url.includes('badcert29'));
      await wait(async () => (await state()).x29.error?.kind === 'cert', 'cert kind');
      s = await state();
      assert.equal(s.x29.error.kind, 'cert');
      await wait(() => shell.evaluate(() => document.querySelector('#error-page').classList.contains('e29-danger') && document.querySelector('#error-title29').textContent === 'Połączenie nie jest prywatne' && document.querySelector('#retry').hidden), 'cert page');
      await snap(shell, 'error-cert');
      await shell.evaluate(() => [...document.querySelectorAll('.e29-extra button')].find(b => b.textContent === 'Szczegóły').click());
      await shell.evaluate(() => document.querySelector('#error-more29 .e29-danger-link').click());
      await wait(async () => { const t = await active(); return !t.error && !t.loading && t.url.startsWith('https://badcert29.example'); }, 'continue past certificate', 25000);
      const pg = await wait(() => tabPage(u => u.startsWith('https://badcert29.example')), 'cert page tab');
      assert.equal(await pg.evaluate(() => document.querySelector('h1').textContent), 'Strona z własnym certyfikatem');
      ok('a bad certificate shows a warning, and "continue" opens the page only after the user asks');
    } else console.log('  - openssl missing: certificate check skipped');

    /* ---------- look-alike addresses ---------- */
    await go(`${base}/plain`, t => t.url.endsWith('/plain') && !t.loading);
    await act('navigate', `http://paypa1.com:${port}/plain`);
    await wait(async () => (await state()).x29.error?.kind === 'phish', 'phish warning');
    s = await state();
    assert.equal(s.x29.error.real, 'paypal.com');
    await wait(() => shell.evaluate(() => document.querySelector('#error-title29').textContent === 'Ta strona może być niebezpieczna' && /paypa1\.com/.test(document.querySelector('#error-message').textContent) && [...document.querySelectorAll('.e29-extra button')].some(b => b.textContent === 'Przejdź do paypal.com')), 'phish page');
    await snap(shell, 'phish');
    await shell.evaluate(() => [...document.querySelectorAll('.e29-extra button')].find(b => b.textContent === 'Wróć').click());
    await wait(async () => { const t = await active(); return !t.error && t.url.endsWith('/plain') && t.url.startsWith(base); }, 'back to safety');
    await act('navigate', `http://paypa1.com:${port}/plain`);
    await wait(async () => (await state()).x29.error?.kind === 'phish', 'phish again');
    await shell.evaluate(() => [...document.querySelectorAll('.e29-extra button')].find(b => b.textContent === 'Szczegóły').click());
    await shell.evaluate(() => document.querySelector('#error-more29 .e29-danger-link').click());
    await wait(async () => { const t = await active(); return !t.error && !t.loading && t.url.startsWith('http://paypa1.com'); }, 'opened on request');
    ok('an address that imitates PayPal is stopped before it loads; "back" returns, "open anyway" works');

    /* ---------- link previews ---------- */
    await go(`${base}/links`, t => t.url.endsWith('/links') && !t.loading);
    const links = await wait(() => tabPage(u => u.endsWith('/links')), 'links tab');
    await links.bringToFront().catch(() => {});
    const box = await links.locator('#l1').boundingBox();
    await links.mouse.move(box.x + 10, box.y + box.height / 2);
    const card = await wait(async () => (await links.evaluate(() => window.__orbit29test?.().card)), 'preview card', 15000);
    assert.equal(card.title, 'Komety wracają');
    assert.equal(card.desc, 'Krótki opis artykułu o kometach.');
    assert.ok(card.image, 'image as data: URL');
    assert.match(card.site, /Gazeta Orbit/);
    await snap(links, 'preview');
    await links.mouse.move(5, 600);
    await wait(async () => (await links.evaluate(() => window.__orbit29test?.().card)) === null, 'card hides');
    ok('holding the cursor on a link shows its title, image and description');

    /* ---------- reading time ---------- */
    await go(`${base}/article`, t => t.url.endsWith('/article') && !t.loading);
    s = await wait(async () => { const x = await state(); return x.x29.reading && x; }, 'reading time');
    assert.ok(s.x29.reading.words > 1500, String(s.x29.reading.words));
    assert.equal(s.x29.reading.minutes, Math.ceil(s.x29.reading.words / 200));
    await wait(() => shell.evaluate(m => !document.querySelector('#read29').hidden && document.querySelector('#read29 span').textContent === `${m} min`, s.x29.reading.minutes), 'chip');
    const art = await wait(() => tabPage(u => u.endsWith('/article')), 'article tab');
    await art.evaluate(() => scrollTo(0, document.documentElement.scrollHeight / 2));
    await wait(async () => (await art.evaluate(() => window.__orbit29test?.().bar)) > 30, 'progress bar');
    await wait(async () => (await state()).x29.reading.progress > 0.3, 'progress reported');
    await snap(shell, 'reading');
    ok('articles show reading time in the address bar and a progress bar on top');

    /* ---------- memory and CPU of a tab ---------- */
    const r = await shell.evaluate(() => { const e = document.querySelector('.tab.active,.tab[aria-selected="true"]') || document.querySelector('.tab'); const b = e.getBoundingClientRect(); return { x: b.x, y: b.bottom }; });
    await act('tab-preview', { id: (await state()).activeId, x: r.x, y: r.y + 6 });
    const tp = await wait(() => panelOf('tab-preview'), 'tab preview');
    await wait(() => tp.evaluate(() => /\d+ MB|GB/.test(document.querySelector('#preview-res29')?.textContent || '') && /Procesor/.test(document.querySelector('#preview-res29').textContent)), 'usage row', 15000);
    await snap(tp, 'usage');
    await act('tab-preview-hide');
    ok('the tab preview shows how much memory and CPU the tab uses');

    /* ---------- masked e-mails ---------- */
    await act('emails29-base', 'jan.test@gmail.com');
    await go(`http://sklep29.example:${port}/signup`, t => t.url.includes('sklep29.example') && !t.loading);
    const su = await wait(() => tabPage(u => u.includes('sklep29.example')), 'signup tab');
    await su.click('#email');
    await wait(async () => (await su.evaluate(() => window.__orbit29test?.().chip)), 'mail chip');
    await su.evaluate(() => window.__orbit29test().chipClick());
    const menu = await wait(async () => (await su.evaluate(() => window.__orbit29test().menu)), 'mask menu');
    assert.equal(menu[0], 'jan.test+sklep29@gmail.com');
    assert.equal(menu[1], 'Adres jednorazowy');
    await snap(su, 'mask-menu');
    await su.evaluate(() => window.__orbit29test().press(0));
    assert.equal(await su.inputValue('#email'), 'jan.test+sklep29@gmail.com');
    await su.fill('#email', ''); await su.click('h1'); await su.click('#email');
    await wait(async () => (await su.evaluate(() => window.__orbit29test?.().chip)), 'chip again');
    await su.evaluate(() => window.__orbit29test().chipClick());
    await wait(async () => (await su.evaluate(() => window.__orbit29test().menu))?.length >= 2, 'menu again');
    await su.evaluate(() => window.__orbit29test().press(1));
    await wait(async () => /^orbit[a-z0-9]{10}@orbit29\.test$/.test(await su.inputValue('#email')), 'temp address filled');
    assert.equal(mailbox.accounts.length, 1);
    const stored = JSON.parse(await fs.readFile(path.join(profile, 'masked-emails.json'), 'utf8'));
    assert.equal(stored.aliases.length, 2);
    assert.equal(stored.inboxes[0].host, 'sklep29.example');
    await act('navigate', 'orbit://emails');
    const ep = await wait(() => panelOf('emails'), 'emails page');
    await wait(() => ep.evaluate(() => /Witaj w sklepie/.test(document.querySelector('#page-emails').textContent)), 'message listed', 15000);
    await ep.evaluate(() => document.querySelector('.e29-msg-head').click());
    await wait(() => ep.evaluate(() => /Kod: 1234/.test(document.querySelector('.e29-text')?.textContent || '')), 'message text');
    assert.ok(!(await ep.evaluate(() => document.body.textContent.includes('tok29'))), 'token never shown');
    await snap(ep, 'emails');
    ok('sign-up forms offer a +alias or a disposable inbox; mail is read on orbit://emails');

    /* ---------- Orbit Wrapped ---------- */
    await act('navigate', 'orbit://wrapped');
    const wp = await wait(() => panelOf('wrapped'), 'wrapped page');
    await wait(() => wp.evaluate(() => document.querySelector('.w29-hero strong')?.textContent === '2 h 35 min'), 'hero total');
    const w = (await act('state')).x29;
    const ws = await wp.evaluate(() => ({ top: document.querySelector('.w29-top .w29-host')?.textContent, ads: [...document.querySelectorAll('.w29-stat')].map(s => s.textContent).join('|') }));
    assert.equal(ws.top, 'youtube.com');
    assert.match(ws.ads, /120/);
    await snap(wp, 'wrapped-week');
    await wp.evaluate(() => [...document.querySelectorAll('.w29-seg button')][1].click());
    await wait(() => wp.evaluate(() => document.querySelector('.w29-seg button.on')?.textContent === 'Miesiąc' && document.querySelectorAll('.w29-day').length === 30), 'month view');
    ok('Orbit Wrapped sums up the week or month: time, top sites, blocked ads, saved time');

    /* ---------- hardware acceleration ---------- */
    await go(`${base}/plain`, t => t.url === `${base}/plain` && !t.loading);
    const plain = await wait(() => tabPage(u => u === `${base}/plain`), 'a web tab');
    assert.equal(await drm(plain), true, 'hardware DRM available with acceleration on');
    await act('navigate', 'orbit://settings');
    const sp = await wait(() => panelOf('settings'), 'settings');
    await sp.evaluate(() => document.querySelector('[data-toggle="hardwareAcceleration"]').click());
    await wait(() => sp.evaluate(() => document.querySelector('[data-toggle="hardwareAcceleration"]').getAttribute('aria-checked') === 'false' && !document.querySelector('#hw29-note').hidden), 'restart note');
    await snap(sp, 'settings');
    await quit();
    assert.equal(JSON.parse(await fs.readFile(path.join(profile, 'preferences.json'), 'utf8')).hardwareAcceleration, false);
    await launch(9692);
    await go(`${base}/plain`, t => t.url.endsWith('/plain') && !t.loading);
    const p2 = await wait(() => tabPage(u => u.endsWith('/plain')), 'plain tab');
    assert.equal(await drm(p2), false, 'no hardware-protected video without acceleration');
    ok('turning off hardware acceleration takes effect after a restart (protected video becomes capturable)');

    /* ---------- verified repo.orbit ---------- */
    await act('navigate', 'repo.orbit');
    await wait(async () => { const t = await active(); return t.url.startsWith('https://github.com/tofikdeveloper/OrbitBrowser'); }, 'repo.orbit');
    s = await state();
    assert.equal(s.x29.shown, 'repo.orbit');
    assert.equal(s.x29.verified, true);
    await wait(() => shell.evaluate(() => document.querySelector('#address').value === 'repo.orbit' && document.querySelector('#status-icon').getAttribute('href') === '#i-verified'), 'address shows repo.orbit');
    const st = await shell.evaluate(() => { const b = document.querySelector('#address-status').getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; });
    await act('site-info', { rect: st });
    const si = await wait(() => panelOf('site-info'), 'site info');
    await wait(() => si.evaluate(() => /oficjalnym repozytorium Orbit - została ona zweryfikowana przez TeamOrbit/.test(document.querySelector('.v29')?.textContent || '') && document.querySelector('#site-host').textContent === 'repo.orbit'), 'verified note');
    await snap(si, 'verified');
    ok('repo.orbit opens Orbit\'s repository, keeps "repo.orbit" in the address bar and shows the verified badge');

    console.log(`features29: ${passed} checks passed`);
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await quit();
    server.close(); tls?.close();
  }
})();
