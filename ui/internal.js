'use strict';
const $ = selector => document.querySelector(selector);
const api = window.orbit;
const pages = {omnibox:["Podpowiedzi","search",""],"tab-search":["Szukaj w kartach","search",""],devkit:["Narzędzia twórcy","code",""],source:["Źródło strony","code",""],"address-menu":["Pasek adresu","search",""],qr:["Kod QR strony","grid",""],"site-info":["Informacje o witrynie","shield",""],notes:["Notatki","book","Notatki zapisane w profilu."],peek:["Podgląd linku","globe",""],"autofill-pick":["Wypełnij formularz","note",""],"bookmark-folder":["Folder zakładek","folder",""],"bookmark-menu":["Menu zakładek","star",""],"nav-history":["Historia karty","history",""],"permission23":["Uprawnienia strony","shield",""],"prompt25":["Pytanie strony","info",""],"passwords":["Hasła","lock","Hasła zapisane w Orbit."],"phone":["Połącz telefon","qr","Orbit na Androidzie."],"mixer":["Mikser dźwięku","volume",""],"highlights":["Zakreślenia","edit","Zakreślony tekst ze stron."],"achievements":["Osiągnięcia","sparkle","Twoje odznaki w Orbit."],"achievement-toast":["Nowe osiągnięcie","sparkle",""],"wrapped":["Orbit Wrapped","sparkle","Twój tydzień i miesiąc w sieci."],"emails":["Maskowane e-maile","note","Aliasy i adresy jednorazowe."],autofill:["Adresy i autouzupełnianie","note","Dane do formularzy."],"screen-time":["Czas na stronach","history","Dzienne limity stron."],stats:["Statystyki ochrony","shield","Zablokowane reklamy i trackery."],welcome:["Welcome to Orbit","orbit",""],updates:["Orbit updates","info",""],themes:["Motywy","settings","Wybierz swój wygląd Orbit."],"group-list":["Karty w grupie","grid",""],tools:["Narzędzia Orbit","settings",""],"split-picker":["Podzielony widok","grid",""],"group-edit":["Grupa kart","grid",""],translate:["Tłumacz stronę","globe",""],"capture-select":["Zrzut ekranu","grid",""],"capture-editor":["Edytor zrzutu","grid",""],"capture-toast":["Zrzut gotowy","grid",""], "profile-menu":["Profile Orbit","orbit",""],profiles:["Profile Orbit","orbit","Twoje osobne przestrzenie."], "bookmark-edit":["Edytuj zakładkę","star",""], "tab-preview":["Podgląd karty","grid",""],"tab-context":["Menu karty","grid",""], appearance:['Wygląd','settings','Kolory i tapety.'],'extension-heading':['Panel rozszerzenia','grid','Panel dodatku.'],menu:['Menu Orbit','settings','Menu przeglądarki.'], 'extension-menu':['Rozszerzenia','puzzle','Szybki dostęp do dodatków.'], import:['Import danych','arrow','Przenieś zakładki i historię.'], protection: ["Ochrona", "shield", "Reklamy i trackery pod kontrolą."], extensions: ['Rozszerzenia', 'grid', 'Twoje dodatki Chromium.'], control: ['Orbit Control', 'control', 'Zasoby, karty, wygląd i sociale.'], newtab: ['Nowa karta', 'home', 'Początek nowych odkryć.'], settings: ['Ustawienia', 'settings', 'Wygląd, wyszukiwanie i Twoje preferencje.'], history: ['Historia', 'history', 'Ostatnio odwiedzane strony.'], downloads: ['Pobrane', 'download', 'Postęp pobierania i zapisane pliki.'], bookmarks: ['Zakładki', 'star', 'Twoje ulubione miejsca w sieci.'], about: ['O przeglądarce', 'info', 'Wersja aplikacji i jej silnika.'], urls: ['Widoki Orbit', 'grid', 'Wszystkie strony wewnętrzne.'] };
const pageName = location.pathname.replace(/^\/panels\//,'') || 'newtab';
let route = pages[pageName] ? pageName : 'not-found';
let current, listSignature, toastTimer, confirmAction;
document.title = pages[route]?.[0] || 'Nieznana strona';
document.body.dataset.page = route;
const panelMode = new URLSearchParams(location.search).get('panel'); if(panelMode) document.body.classList.add('app-view', panelMode==='popup'?'popup-view':panelMode==='drawer'?'drawer-view':'full-view');
$('#start-page').hidden = route !== 'newtab';
if (route !== 'newtab') $(`#page-${route}`).hidden = false;
document.querySelector(`[data-page-link="${route}"]`)?.classList.add('active');
document.querySelectorAll('form').forEach(form => form.addEventListener('submit', event => event.preventDefault()));
function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use'); use.setAttribute('href', `#i-${name}`); svg.append(use); return svg;
}
function element(tag, cls, text) { const node = document.createElement(tag); if (cls) node.className = cls; if (text !== undefined) node.textContent = text; return node; }
const act = async (type, value) => { if (!api) return; const state = await api.action(type, value); if (state) update(state); return state; };
function showNotice(text) {
  $('#toast').textContent = text; $('#toast').hidden = false; clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { $('#toast').hidden = true; }, 3000);
}
function applyPreferences(state) {
  const p = state.preferences;
  document.documentElement.dataset.theme = state.dark ? 'dark' : 'light';
  document.documentElement.dataset.accent = p.accent;
  document.documentElement.dataset.motion = p.animations ? 'on' : 'off';
  document.querySelectorAll('[data-theme-option]').forEach(button => button.setAttribute('aria-pressed', String(button.dataset.themeOption === p.theme)));
  document.querySelectorAll('[data-accent-option]').forEach(button => button.setAttribute('aria-pressed', String(button.dataset.accentOption === p.accent)));
  document.querySelectorAll('[data-toggle]').forEach(button => button.setAttribute('aria-checked', String(p[button.dataset.toggle])));
  document.querySelectorAll('[data-pref]').forEach(input => { input.value = p[input.dataset.pref]; });
  if (document.activeElement !== $('#home-url')) { $('#home-url').value = p.homePage; $('#home-url').defaultValue = p.homePage; }
  $('#engine-name').textContent = ({duckduckgo:'DuckDuckGo',google:'Google',bing:'Bing',brave:'Brave',ecosia:'Ecosia',startpage:'Startpage',yandex:'Yandex'}[p.searchEngine]||(p.searchEngine==='custom'?(window.OrbitI18n?.t('Własna wyszukiwarka')||'Własna wyszukiwarka'):'DuckDuckGo'));
}
function update(state) {
  current = state; applyPreferences(state);
  $('#orbit-version').textContent = state.versions.orbit;
  $('#chromium-version').textContent = state.versions.chromium;
  $('#rust-version').textContent = state.versions.rust;
  if (['history', 'downloads', 'bookmarks'].includes(route)) {
    const signature = JSON.stringify(state[route === 'downloads' ? 'downloads' : route]);
    if (signature !== listSignature) { listSignature = signature; renderList(); }
  }
}
function empty(target, name, title, description) {
  const box = element('div', 'empty-state'); box.append(icon(name), element('h3', '', title), element('p', '', description)); target.append(box);
}
function hostname(url) { try { return new URL(url).hostname; } catch { return ''; } }
function record(title, subtitle, name, url) {
  const row = element('div', 'record-row');
  const badge = element('span', 'record-icon'); if(url)window.OrbitFavicon?.set(badge,url);else badge.append(icon(name));
  const body = element('div', 'record-body');
  const heading = element(url ? 'button' : 'span', 'record-title', title);
  if (url) { heading.title = url; heading.addEventListener('click', () => act('navigate', url)); }
  body.append(heading, element('span', 'record-subtitle', subtitle)); row.append(badge, body); return row;
}
function rowButton(label, name, callback) { const button = element('button', 'record-action'); button.title = label; button.setAttribute('aria-label', label); button.append(icon(name)); button.addEventListener('click', callback); return button; }
function bytes(size) { if (!Number.isFinite(size) || size <= 0) return '0 B'; const index = Math.min(3, Math.floor(Math.log(size) / Math.log(1024))); return `${(size / 1024 ** index).toLocaleString(window.OrbitI18n?.locale||'en-US', { maximumFractionDigits: 1 })} ${['B', 'KB', 'MB', 'GB'][index]}`; }
function renderList() {
  if (!current) return;
  if (route === 'history') {
    const target = $('#history-list'), query = $('#history-search').value.toLocaleLowerCase('pl'); target.replaceChildren();
    const items = current.history.filter(item => `${item.title} ${item.url}`.toLocaleLowerCase('pl').includes(query));
    $('#history-count').textContent = `${current.history.length} zapisanych odwiedzin`;
    if (!items.length) return empty(target, 'history', query ? 'Brak pasujących stron.' : 'Tu zacznie się Twoja historia.', query ? 'Spróbuj innego hasła.' : 'Odwiedzone strony pojawią się tutaj, gdy włączone jest zapisywanie historii.');
    let previousDay;
    for (const item of items.slice(0,500)) {
      const date = new Date(item.visitedAt), day = date.toLocaleDateString(window.OrbitI18n?.locale||'en-US', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
      if (day !== previousDay) { target.append(element('h2', 'list-date', day)); previousDay = day; }
      const row = record(item.title || hostname(item.url), hostname(item.url), 'globe', item.url);
      row.append(element('time', 'record-time', date.toLocaleTimeString(window.OrbitI18n?.locale||'en-US', { hour: '2-digit', minute: '2-digit' })), rowButton('Usuń wpis z historii', 'close', () => act('history-remove', item.id))); target.append(row);
    }
  } else if (route === 'bookmarks') {
    const target = $('#bookmark-list'), query = $('#bookmark-search').value.toLocaleLowerCase('pl');
    const previous = new Map([...target.querySelectorAll('details')].map(d => [d.dataset.folder, d.open])); target.replaceChildren();
    const items = current.bookmarks.filter(item => `${item.title} ${item.url}`.toLocaleLowerCase('pl').includes(query));
    if (!items.length) return empty(target, 'star', query ? 'Nie ma takiej zakładki.' : 'Miejsce na Twoje ulubione strony.', 'Dodaj pierwszą zakładkę gwiazdką na pasku adresu.');
    const groups = new Map();
    for (const item of items) {
      const folder = item.folder || 'Pasek zakładek';
      if (!groups.has(folder)) groups.set(folder, []); groups.get(folder).push(item);
    }
    for (const [folder, entries] of groups) {
      const details = element('details', 'bookmark-folder'); details.dataset.folder = folder; details.open = Boolean(query) || previous.get(folder) !== false;
      const summary = element('summary'); summary.append(icon('folder'), element('span', '', folder), element('small', '', String(entries.length))); details.append(summary);
      entries.forEach(item => { const row = record(item.title, item.url, 'star', item.url); row.append(rowButton('Usuń zakładkę', 'trash', () => act('bookmark-remove', item.url))); details.append(row); }); target.append(details);
    }
  } else if (route === 'downloads') {
    const target = $('#download-list'); target.replaceChildren();
    $('#download-count').textContent = `${current.downloads.length} plików na liście`;
    $('#downloads-clear').disabled = !current.downloads.some(item => item.status !== 'progressing');
    if (!current.downloads.length) return empty(target, 'download', 'Jeszcze nic tu nie wylądowało.', 'Pobrane pliki i postęp pobierania pojawią się w tym miejscu.');
    current.downloads.forEach(item => {
      const status = { completed: 'Zapisano', progressing: 'Pobieranie', cancelled: 'Anulowano', interrupted: 'Przerwano' }[item.status] || 'Przerwano';
      const row = record(item.name, `${status} · ${bytes(item.received)}${item.size > 0 ? ` / ${bytes(item.size)}` : ''} · ${hostname(item.url)}`, 'download');
      if (item.status === 'progressing') {
        const progress = element('progress', 'download-progress'); progress.max = Math.max(item.size, 1); if (item.size > 0) progress.value = item.received;
        progress.setAttribute('aria-label', `Postęp: ${item.name}`); row.querySelector('.record-body').append(progress);
        row.append(rowButton('Anuluj pobieranie', 'close', () => act('download-cancel', item.id)));
      } else if (item.status === 'completed') row.append(rowButton('Pokaż w folderze', 'folder', () => act('download-reveal', item.id)));
      target.append(row);
    });
  }
}
document.querySelectorAll('[data-theme-option]').forEach(button => button.addEventListener('click', () => act('preferences', { theme: button.dataset.themeOption })));
document.querySelectorAll('[data-accent-option]').forEach(button => button.addEventListener('click', () => act('preferences', { accent: button.dataset.accentOption })));
document.querySelectorAll('[data-toggle]').forEach(button => button.addEventListener('click', () => act('preferences', { [button.dataset.toggle]: !current.preferences[button.dataset.toggle] })));
document.querySelectorAll('[data-pref]').forEach(input => input.addEventListener('change', () => act('preferences', { [input.dataset.pref]: input.dataset.pref === 'zoom' ? Number(input.value) : input.value })));
$('#home-form').addEventListener('submit', async () => {
  let url = $('#home-url').value.trim();
  if (!/^[a-z][a-z\d+.-]*:\/\//i.test(url)) url = `https://${url}`;
  try { const parsed = new URL(url); if (!['http:', 'https:', 'orbit:'].includes(parsed.protocol) || (parsed.protocol === 'orbit:' && !pages[parsed.hostname])) throw new Error(); }
  catch { showNotice('Wpisz adres HTTP, HTTPS lub np. orbit://newtab.'); return; }
  await act('preferences', { homePage: url }); $('#home-url').value = current.preferences.homePage; showNotice('Zapisano stronę startową');
});
$('#settings-search').addEventListener('input', () => {
  const query = $('#settings-search').value.toLocaleLowerCase('pl'); let visible = 0;
  document.querySelectorAll('.settings-section').forEach(section => { section.hidden = query ? !`${section.textContent} ${section.dataset.keywords}`.toLocaleLowerCase('pl').includes(query) : section.id !== (document.body.dataset.settingsCategory || 'general'); if (!section.hidden) visible++; });
  $('#settings-empty').hidden = visible !== 0; $('.section-tabs').hidden = Boolean(query);
});
for (const id of ['history-search', 'bookmark-search']) $(`#${id}`).addEventListener('input', renderList);
document.querySelectorAll('.section-tabs a').forEach(link => link.addEventListener('click', () => { document.querySelectorAll('.section-tabs a').forEach(item => item.classList.toggle('selected', item === link)); }));
const hashLink = document.querySelector(`.section-tabs a[href="${location.hash.replace(/[^#a-z-]/g, '')}"]`); if (hashLink) { document.querySelector('.section-tabs .selected')?.classList.remove('selected'); hashLink.classList.add('selected'); }
$('#search-form').addEventListener('submit', () => act('navigate', $('#search').value));
document.querySelectorAll('[data-url]').forEach(button => button.addEventListener('click', () => act('navigate', button.dataset.url)));
$('#date').textContent = new Date().toLocaleDateString(window.OrbitI18n?.locale||'en-US', { weekday: 'long', day: 'numeric', month: 'long' });
$('#downloads-folder').addEventListener('click', () => act('downloads-folder'));
$('#downloads-clear').addEventListener('click', () => act('downloads-clear'));
document.querySelectorAll('[data-confirm]').forEach(button => button.addEventListener('click', () => {
  confirmAction = button.dataset.confirm;
  $('#confirm-title').textContent = confirmAction === 'history' ? 'Wyczyścić historię?' : 'Wrócić do ustawień domyślnych?';
  $('#confirm-description').textContent = confirmAction === 'history' ? 'Usuniemy listę odwiedzonych stron z tego urządzenia. Zakładki, ciasteczka i pobrane pliki pozostaną zachowane.' : 'Przywrócimy jasny motyw, niebieski akcent i domyślne opcje przeglądania. Twoje zakładki, historia i pliki pozostaną zachowane.';
  $('#confirm-accept').textContent = confirmAction === 'history' ? 'Wyczyść historię' : 'Przywróć'; $('#confirm-dialog').showModal(); $('#confirm-cancel').focus();
}));
$('#confirm-cancel').addEventListener('click', () => $('#confirm-dialog').close());
$('#confirm-accept').addEventListener('click', () => { $('#confirm-dialog').close(); act(confirmAction === 'history' ? 'history-clear' : 'preferences-reset'); });
$('#confirm-dialog').addEventListener('click', event => { if (event.target === $('#confirm-dialog')) { const rect = event.target.getBoundingClientRect(); if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) event.target.close(); } });
Object.entries(pages).forEach(([key, [title, name, description]]) => {
  if (key === 'themes' || key === 'mixer' || key === 'achievement-toast') return; // Custom look replaces the theme gallery; the mixer opens from the toolbar
  const link = element('a', 'url-card'); link.href = `orbit://${key}`;
  const badge = element('span', 'url-icon'); badge.append(icon(name));
  link.append(badge, element('h3', '', title), element('code', '', `orbit://${key}`), element('p', '', description), icon('arrow')); $('#url-list').append(link);
});
document.addEventListener('keydown', event => { if (event.key === '/' && !['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement.tagName) && route === 'settings') { event.preventDefault(); $('#settings-search').focus(); } });
if (api) { api.onState(update); api.onNotice(showNotice); act('ui-state'); }
else if (route !== 'not-found') showNotice('Nie udało się połączyć z przeglądarką. Odśwież kartę.');
window.__orbitRoute=(next,mode,hash,state)=>{
  if(!pages[next])return;
  route=next;listSignature=undefined;
  history.replaceState(null,'',`/panels/${next}?panel=${mode}${hash||''}`);
  document.title=pages[next][0];document.body.dataset.page=next;
  document.body.className=`internal-body app-view ${mode==='popup'?'popup-view':mode==='drawer'?'drawer-view':'full-view'}${next==='appearance'?' appearance-view':''}${next==='extension-heading'?' extension-heading-view':''} ready`;
  document.querySelectorAll('.pages>.page, .page').forEach(s=>s.hidden=s.id!==`page-${next}`);
  $('#start-page').hidden=true;
  document.querySelectorAll('dialog[open]').forEach(d=>d.close());
  window.scrollTo(0,0);
  if(next==='settings')document.querySelector(`[data-category="${(hash||'#general').slice(1)}"]`)?.click();
  if(state)window.__orbitEvent?.('state',state);
  document.body.getBoundingClientRect();
  api.action('panel-routed',[next,hash||'']);
  api.action('panel-ready',next);
};
document.body.classList.add('ready');
