(() => {
  'use strict';
  const box = document.querySelector('#browser-menu');
  if (!box || !window.orbit) return;
  const act = (a, v) => window.orbit.action(a, v);
  const svg = name => {
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    u.setAttribute('href', '#i-' + name); s.append(u); return s;
  };
  const row = (label, action, icon, key) => {
    const b = document.createElement('button');
    b.className = 'menu-row'; b.dataset.orbit17 = action;
    b.append(svg(icon), document.createTextNode(label));
    if (key) { const k = document.createElement('kbd'); k.textContent = key; b.append(k); }
    b.addEventListener('click', () => act(action, action === 'navigate' ? 'orbit://stats' : undefined));
    return b;
  };
  function install() {
    if (box.querySelector('[data-orbit17]')) return;
    const rows = [...box.querySelectorAll(':scope > .menu-row')];
    const newTab = rows.find(r => r.textContent.includes('Ctrl+T') && !r.textContent.includes('Shift'));
    const restore = row('Przywróć zamkniętą kartę', 'reopen-tab', 'history', 'Ctrl+Shift+T');
    (newTab ? newTab.after(restore) : box.prepend(restore));
    const pageTools = [
      row('Znajdź na stronie', 'find', 'search', 'Ctrl+F'),
      row('Tryb czytania', 'reader', 'book', 'F9'),
      row('Kopiuj adres strony', 'copy-url', 'external', ''),
      row('Statystyki ochrony', 'navigate', 'chart', '')
    ];
    const zoom = box.querySelector('.menu-zoom');
    if (zoom) zoom.before(...pageTools); else box.append(...pageTools);
    window.OrbitI18n?.refresh(box);
  }
  install();
  new MutationObserver(install).observe(box, { childList: true });
})();
