(() => {
  'use strict';
  if (window.top !== window || (location.origin !== 'https://orbit.shell' || (location.pathname !== '/index.html' && !location.pathname.startsWith('/panels/')))) return;
  let nextId = 0;
  const pending = new Map();
  const listeners = { state: new Set(), focus: new Set(), notice: new Set() };
  const action = (type, value) => new Promise((resolve, reject) => {
    const id = ++nextId;
    const timer = setTimeout(() => { pending.delete(id); reject(new Error('Brak odpowiedzi Orbit')); }, 15000);
    pending.set(id, { resolve, reject, timer });
    window.ipc.postMessage(JSON.stringify({ id, type, value }));
  });
  Object.defineProperty(window, '__orbitReply', { value: (id, state) => {
    const request = pending.get(id); if (!request) return;
    clearTimeout(request.timer); pending.delete(id); request.resolve(state);
  } });
  Object.defineProperty(window, '__orbitEvent', { value: (type, value) => { for (const callback of listeners[type] || []) callback(value); } });
  Object.defineProperty(window, 'orbit', { value: Object.freeze({
    action,
    onState: callback => { listeners.state.add(callback); return () => listeners.state.delete(callback); },
    onFocusAddress: callback => listeners.focus.add(callback),
    onNotice: callback => listeners.notice.add(callback)
  }) });
  document.addEventListener('click', event => {
    const link = event.target.closest?.('a[href]');
    if (!link) return;
    const href = link.getAttribute('href');
    if (href.startsWith('orbit://') || href.startsWith('chrome://')) {
      event.preventDefault(); action(event.ctrlKey ? 'new-tab-url' : 'navigate', href);
    }
  });
  if (location.pathname === '/index.html') {
    document.addEventListener('mousedown', event => {
      if (event.button === 0 && event.target.closest('.titlebar') && !event.target.closest('button, #tabs')) action('drag');
    });
    document.addEventListener('dblclick', event => {
      if (event.target.closest('.titlebar') && !event.target.closest('button, #tabs')) action('maximize');
    });
  }
})();
