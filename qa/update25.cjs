// End-to-end check of updating Orbit from a GitHub release, without
// downloading the app again by hand: two isolated QA installers (own AppId,
// own folder under work/, own shortcuts) and a local stand-in for the GitHub
// API. Nothing touches a real Orbit installation or the user's profile.
require('./legacy-env16.cjs');
const { chromium } = require('playwright-core'), { spawn, execFileSync } = require('node:child_process'), fs = require('node:fs'), path = require('node:path'), http = require('node:http'), crypto = require('node:crypto'), assert = require('node:assert');
const project = path.resolve(__dirname, '..');
const id = crypto.randomBytes(6).toString('hex');
const root = path.join(project, 'work', `update25-${id}`), dir = path.join(root, 'Orbit QA'), profile = path.join(root, 'profile');
const appId = `OrbitBrowser.InstallerQA.${id}`, regKey = `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\${appId}_is1`;
const ISCC = 'C:\\Program Files\\Inno Setup 7\\ISCC.exe';
const PORT = 9671;
let browser, passed = 0;
const ok = name => { passed++; console.log('  ✓', name); };
const delay = ms => new Promise(r => setTimeout(r, ms));
async function wait(fn, label, ms = 30000) { const end = Date.now() + ms; let last; while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await delay(150); } throw new Error('timeout: ' + label + (last ? ' (' + last.message + ')' : '')); }
const ps = cmd => execFileSync('powershell', ['-NoProfile', '-Command', cmd], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
const regVersion = () => { try { return ps(`(Get-ItemProperty -LiteralPath 'Registry::${regKey}' -ErrorAction Stop).DisplayVersion`); } catch { return ''; } };
const orbitPids = () => ps(`Get-CimInstance Win32_Process -Filter "Name='Orbit.exe'" | Where-Object { $_.ExecutablePath -eq '${path.join(dir, 'Orbit.exe').replace(/'/g, "''")}' } | ForEach-Object { $_.ProcessId }`).split(/\s+/).filter(Boolean).map(Number);
function build(version, out) {
  fs.mkdirSync(out, { recursive: true });
  execFileSync(ISCC, ['--quiet', `--define=AppExe=${path.join(project, 'target', 'release', 'Orbit.exe')}`, `--define=AppVersion=${version}`, '--define=OrbitTestBuild=1', `--define=OrbitTestId=${id}`, `--output-dir=${out}`, path.join(project, 'installer', 'Orbit.iss')], { stdio: 'inherit' });
  return path.join(out, 'Orbit-Browser-QA-Setup.exe');
}
async function connect() {
  browser = await wait(async () => { try { return await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`); } catch { return null; } }, 'cdp', 60000);
  const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.isClosed());
  const shell = await wait(() => pages().find(p => p.url().startsWith('https://orbit.shell/index.html')), 'shell');
  const act = (t, v) => shell.evaluate(([t, v]) => orbit.action(t, v), [t, v]);
  await wait(async () => (await act('state')).ready, 'ready');
  return { pages, act, state: () => act('state') };
}
(async () => {
  let server, current = null;
  try {
    if (regVersion()) throw new Error('QA registry key already exists');
    console.log('building QA installers', id);
    const oldSetup = build('0.24.0', path.join(root, 'build-old'));
    const newSetup = build('0.24.1', path.join(root, 'build-new'));
    const bytes = fs.readFileSync(newSetup), digest = crypto.createHash('sha256').update(bytes).digest('hex');
    let goodDigest = false;
    server = http.createServer((q, r) => {
      if (q.url.startsWith('/releases/latest')) {
        r.setHeader('Content-Type', 'application/json');
        r.end(JSON.stringify({ tag_name: 'v0.24.1', html_url: 'https://github.com/tofikdeveloper/OrbitBrowser/releases/tag/v0.24.1', assets: [
          { name: 'Orbit-Browser-0.24.1-Setup.exe', size: bytes.length, digest: 'sha256:' + (goodDigest ? digest : 'f'.repeat(64)), browser_download_url: `http://127.0.0.1:${server.address().port}/download/Orbit-Browser-0.24.1-Setup.exe` }] }));
        return;
      }
      if (q.url.startsWith('/download/')) { r.setHeader('Content-Type', 'application/octet-stream'); r.setHeader('Content-Length', bytes.length); r.end(bytes); return; }
      r.statusCode = 404; r.end();
    });
    await new Promise(res => server.listen(0, '127.0.0.1', res));
    const api = `http://127.0.0.1:${server.address().port}/releases/latest`;

    // 1. Orbit 0.24.0 installed by its setup
    execFileSync(oldSetup, ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/SP-', '/NORESTART', '/LANG=polish', `/DIR=${dir}`, `/LOG=${path.join(root, 'install-old.log')}`]);
    assert.equal(regVersion(), '0.24.0'); assert.ok(fs.existsSync(path.join(dir, 'unins000.exe')));
    ok('zainstalowano Orbit 0.24.0 (izolowana kopia QA)');

    // 2. it finds the new release on "GitHub"
    fs.mkdirSync(profile, { recursive: true });
    fs.writeFileSync(path.join(profile, 'preferences.json'), JSON.stringify({ uiLanguage: 'pl', setupComplete: true, startup: 'restore' }));
    const env = { ...process.env, ORBIT_TEST_DATA: profile, ORBIT_TEST_UPDATE_URL: api, ORBIT_TEST_SKIP_SETUP: '1', ORBIT_TEST_MUTED: '1', WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-debugging-address=127.0.0.1` };
    spawn(path.join(dir, 'Orbit.exe'), [], { cwd: root, env, stdio: 'ignore', detached: true }).unref();
    current = await connect();
    await current.act('updates-check');
    const updates = await wait(async () => { const u = (await current.state()).experience.updates; return u.status === 'available' && u; }, 'update found');
    assert.equal(updates.version, 'v0.24.1'); assert.equal(updates.asset.size, bytes.length);
    await current.act('navigate', 'orbit://updates');
    const panel = await wait(() => current.pages().find(p => p.url().startsWith('https://orbit.shell/panels/updates?')), 'updates page');
    await panel.locator('#u25-install').waitFor({ state: 'visible' });
    ok('Orbit znajduje nowe wydanie i pokazuje „Pobierz i zainstaluj”');

    // 3. a damaged download is refused
    await panel.locator('#u25-install').click();
    await wait(async () => (await current.state()).x25.update?.status === 'error', 'checksum refused');
    assert.match((await current.state()).x25.update.error, /uszkodzony/);
    assert.equal(regVersion(), '0.24.0');
    ok('plik z niezgodną sumą SHA-256 jest odrzucany, nic się nie instaluje');

    // 4. the real thing: download, install quietly, restart
    goodDigest = true;
    await current.act('updates-check');
    await wait(async () => (await current.state()).experience.updates.asset?.digest === digest, 'fresh release info');
    const before = orbitPids();
    await panel.locator('#u25-install').click();
    await wait(async () => ['downloading', 'ready', 'installing'].includes((await current.state()).x25.update?.status), 'download started', 10000).catch(() => {});
    await browser.close().catch(() => {});
    await wait(() => before.every(pid => !orbitPids().includes(pid)), 'old Orbit closed', 60000);
    ok('Orbit pobiera instalator, uruchamia go i sam się zamyka');
    await wait(() => regVersion() === '0.24.1', 'installed 0.24.1', 120000);
    ok('instalator po cichu podmienia Orbit na nową wersję w tym samym folderze');
    const after = await wait(() => { const p = orbitPids(); return p.length && p; }, 'Orbit started again', 60000);
    assert.ok(after.every(pid => !before.includes(pid)));
    current = await connect();
    const s = await current.state();
    assert.ok(s.ready);
    ok('po aktualizacji Orbit uruchamia się ponownie sam, z tym samym profilem');
    const log = fs.readdirSync(path.join(process.env.TEMP, 'Orbit-update'), { withFileTypes: true }).filter(e => e.isFile()).length;
    console.log('  (pobrane instalatory w %TEMP%\\Orbit-update:', log, ')');
    fs.writeFileSync(path.join(project, 'work/update25-tests.json'), JSON.stringify({ passed, id }, null, 2));
    console.log(`update25: ${passed} checks passed`);
  } catch (e) { console.error(e); process.exitCode = 1; }
  finally {
    try { await browser?.close(); } catch {}
    for (const pid of orbitPids()) { try { process.kill(pid); } catch {} }
    await delay(1500);
    try { if (fs.existsSync(path.join(dir, 'unins000.exe'))) execFileSync(path.join(dir, 'unins000.exe'), ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART']); } catch {}
    await delay(2500);
    try { ps(`Remove-Item -LiteralPath 'Registry::${regKey}' -Recurse -ErrorAction SilentlyContinue`); } catch {}
    try { fs.rmSync(path.join(process.env.TEMP, 'Orbit-update'), { recursive: true, force: true }); } catch {}
    server?.close();
  }
})();
