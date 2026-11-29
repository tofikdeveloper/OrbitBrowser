'use strict';

const $ = selector => document.querySelector(selector);
const api = window.orbit;
let currentState;
let previousId;
let previousURL;
let previousPanel;
let toastTimer;
const act = (type, value) => api.action(type, value);
const motionEnabled = () => document.documentElement.dataset.motion !== 'off' && !matchMedia('(prefers-reduced-motion: reduce)').matches;
function closeAnimated(element, id) {
  if (element.dataset.closing) return;
  element.dataset.closing = 'true';
  if (!motionEnabled()) { act('close-tab', id); return; }
  element.animate([{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(9px)' }], { duration: 130, easing: 'ease-in', fill: 'forwards' }).finished.then(() => act('close-tab', id));
}
function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#i-${name}`);
  svg.append(use);
  return svg;
}
function update(state) {
  if (!state) return;
  currentState = state;
  document.documentElement.dataset.theme = state.dark ? 'dark' : 'light';
  document.documentElement.dataset.accent = state.preferences.accent;
  document.documentElement.dataset.motion = state.preferences.animations ? 'on' : 'off';
  document.documentElement.style.setProperty('--chrome-height', (state.experience?.metrics.chrome||(state.preferences.showBookmarks?124:92))+'px');
  document.body.classList.toggle('hide-bookmarks', !state.preferences.showBookmarks);
  const tab = state.tabs.find(item => item.id === state.activeId);
  if (!tab) return;
  const tabList = $('#tabs');
  const existing = new Map([...tabList.querySelectorAll(":scope > .tab")].map(element => [Number(element.dataset.id), element]));
  state.tabs.forEach((item,index) => {
    let element = existing.get(item.id);
    if (!element) {
      element = document.createElement('div');
      element.className = 'tab';
      element.dataset.id = item.id;
      element.setAttribute('role', 'tab');
      element.tabIndex = 0;
      const title = document.createElement('span');
      title.className = 'tab-title';
      const close = document.createElement('button');
      close.className = 'tab-close';
      close.title = 'Zamknij kartę';
      close.setAttribute('aria-label', 'Zamknij kartę');
      close.append(icon('close'));
      close.addEventListener('click', event => { event.stopPropagation(); closeAnimated(element, item.id); });
      const mark=document.createElement('span');mark.className='tab-favicon';element.append(mark,title,close);
      element.addEventListener('click', () => {act('tab-preview-hide');act('select-tab', item.id);});
      window.installTabTools?.(element,item.id);
      element.addEventListener('keydown', event => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); act('select-tab', item.id); } });
      element.addEventListener('auxclick', event => { if (event.button === 1) closeAnimated(element, item.id); });
      tabList.append(element);
      if (motionEnabled()) element.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'translateY(0)' }], { duration: 230, easing: 'cubic-bezier(.2,.8,.2,1)' });
    }
    existing.delete(item.id);
    if(!state.tools?.groups?.length&&tabList.children[index]!==element)tabList.insertBefore(element,tabList.children[index]||null);
    element.classList.toggle('active', item.id === state.activeId);
    element.setAttribute('aria-selected', String(item.id === state.activeId));
    element.querySelector('.tab-favicon').dataset.faviconInternal=state.incognito?'eye':'orbit';window.OrbitFavicon?.set(element.querySelector('.tab-favicon'),item.url,item.favicon);
    element.title = '';
    element.classList.toggle('frozen',item.frozen);element.classList.toggle('pinned',item.pinned);
    element.querySelector('.tab-title').textContent = (item.discarded ? '↻ ' : item.sleeping ? '◌ ' : '') + (item.url.startsWith('orbit://')?(window.OrbitI18n?.t(item.title)||item.title):item.title);
  });
  existing.forEach(element => element.remove());
  window.renderTabGroups?.(state);
  if (previousId !== state.activeId) tabList.querySelector('.active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  const omniboxSwitch = previousId === state.activeId && previousURL === tab.url && document.activeElement === $('#address') && [previousPanel, state.appPanel?.route].includes('omnibox');
  if (!omniboxSwitch && (previousId !== state.activeId || previousURL !== tab.url || previousPanel !== state.appPanel?.route)) $('#address').value = /^orbit:\/\/newtab\/?$/.test(tab.url) ? '' : (state.x29?.shown || tab.url);
  previousPanel=state.appPanel?.route;
  $('#engine-name').textContent=({duckduckgo:'DuckDuckGo',google:'Google',bing:'Bing',brave:'Brave',ecosia:'Ecosia',startpage:'Startpage',yandex:'Yandex'}[state.preferences.searchEngine]||(state.preferences.searchEngine==='custom'?(window.OrbitI18n?.t('Własna wyszukiwarka')||'Własna wyszukiwarka'):'DuckDuckGo'));
  previousId = state.activeId;
  previousURL = tab.url;
  $('#back').disabled = !state.canGoBack;
  $('#forward').disabled = !state.canGoForward;
  $('#reload').disabled = !tab.url;
  $('#bookmark').disabled = !/^https?:/.test(tab.url);
  $('#reload-icon').setAttribute('href', tab.loading ? '#i-close' : '#i-reload');
  $('#reload').title = tab.loading ? 'Zatrzymaj ładowanie' : 'Odśwież (Ctrl+R)';
  $('#start-page').hidden = tab.url !== 'orbit://newtab' || Boolean(state.appPanel && state.appPanel.ready && !state.appPanel.drawer && !['capture-select','capture-toast','split-picker','group-edit','translate','profile-menu','bookmark-edit','protection','menu','extension-menu','extension-popup','appearance','extension-heading','tab-preview','tab-context','group-list','omnibox','qr','site-info','tab-search','devkit','address-menu','peek','autofill-pick','bookmark-folder','bookmark-menu','nav-history','permission23','prompt25'].includes(state.appPanel.route)) || !state.ready;
  $('#error-page').hidden = !tab.error;
  if (window.__orbitError29) window.__orbitError29(tab, state); else $('#error-message').textContent = tab.error || '';
  document.body.classList.toggle('loading', tab.loading);
  const saved = state.bookmarked ?? state.bookmarks.some(item => item.url === tab.url);
  $('#bookmark').classList.toggle('bookmarked', saved);
  $('#bookmark').setAttribute('aria-label', saved ? 'Usuń zakładkę' : 'Dodaj zakładkę');
  $('#status-icon').setAttribute('href', state.x29?.verified ? '#i-verified' : tab.url.startsWith('orbit:') ? '#i-orbit' : !tab.url ? '#i-search' : tab.url.startsWith('https:') ? '#i-lock' : '#i-globe');
  $('#address-status').title = state.x29?.verified ? (window.OrbitI18n?.t('Zweryfikowana strona Orbit') || 'Zweryfikowana strona Orbit') : tab.url.startsWith('orbit:') ? 'Wewnętrzna strona Orbit' : !tab.url ? 'Nowa karta' : tab.url.startsWith('https:') ? 'Połączenie HTTPS' : 'Połączenie HTTP';
  const bookmarks = $('#bookmarks');
  if (bookmarks.dataset.value !== JSON.stringify(state.bookmarks)) {
    bookmarks.dataset.value = JSON.stringify(state.bookmarks);
    bookmarks.replaceChildren();
    state.bookmarks.slice(0,30).forEach(item => {
      const button = document.createElement('button');
      const mark=document.createElement('span');mark.className='bookmark-favicon';window.OrbitFavicon?.set(mark,item.url);const text=document.createElement('span');text.textContent=item.title;text.dataset.userContent="true";button.append(mark,text);
      button.title = item.url;
      button.addEventListener('click', () => act('navigate', item.url));
      bookmarks.append(button);
    });
  }
  $('#bookmarks-hint').hidden = Boolean(state.bookmarks.length);
}

$('#address-form').addEventListener('submit', event => { event.preventDefault(); act('navigate', $('#address').value); $('#address').blur(); });
$('#search-form').addEventListener('submit', event => { event.preventDefault(); act('navigate', $('#search').value); });
$('#address').addEventListener('keydown', event => { if (event.key === 'Escape') { $('#address').value = currentState?.x29?.shown || currentState?.tabs.find(tab => tab.id === currentState.activeId)?.url || ''; $('#address').blur(); } });
$('#address').addEventListener('focus', () => $('#address').select());
for (const type of ['back', 'forward', 'reload', 'home', 'bookmark', 'menu', 'new-tab']) $(`#${type}`).addEventListener('click', () => act(type));
$('#retry').addEventListener('click', () => act('navigate', currentState.tabs.find(tab => tab.id === currentState.activeId).url));
$('#error-home').addEventListener('click', () => act('home'));
$('#settings').addEventListener('click', () => act('navigate', 'orbit://settings'));
document.querySelectorAll('[data-window]').forEach(button => button.addEventListener('click', () => act(button.dataset.window)));
document.querySelectorAll('[data-url]').forEach(button => button.addEventListener('click', () => act('navigate', button.dataset.url)));
const date = new Date();
$('#date').textContent = date.toLocaleDateString(window.OrbitI18n?.locale||'en-US', { weekday: 'long', day: 'numeric', month: 'long' });
api.onFocusAddress(() => { $('#address').focus(); $('#address').select(); });
api.onState(update);
api.onNotice(text => {
  $('#toast').textContent = text;
  $('#toast').hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { $('#toast').hidden = true; }, 3500);
});
act('ui-state').then(update);
