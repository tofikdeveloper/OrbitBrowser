(() => {
  'use strict';
  const api = window.orbit, $ = selector => document.querySelector(selector);
  let current, signature;
  const act = (type, value) => api.action(type, value);
  const letters = { messenger: 'M', discord: 'D', whatsapp: 'W', telegram: 'T', spotify: 'S', globe: '↗' };
  function update(state) {
    current = state;
    const p = state.preferences, rail = (p.sidebarVisible ? (state.experience?.metrics.rail||56) : 0)+(p.tabsLayout==='vertical'?216:0);
    document.documentElement.style.setProperty('--rail-width', `${rail}px`);
    document.documentElement.style.setProperty('--social-width', `${state.social.width}px`);
    $('#orbit-rail').hidden = !p.sidebarVisible;
    const next = JSON.stringify(p.socialShortcuts);
    if (signature !== next) {
      signature = next; $('#rail-socials').replaceChildren();
      for (const service of p.socialShortcuts) {
        const button = document.createElement('button');
        button.className = `rail-button rail-social ${service.icon}`;
        button.dataset.social = service.id; button.title = service.name;
        button.setAttribute('aria-label', `Otwórz ${service.name}`);
        const mark = document.createElement('span'); mark.className = 'social-letter'; mark.textContent = letters[service.icon] || service.name.slice(0, 1).toUpperCase();
        if (service.icon !== 'globe') { const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), use = document.createElementNS('http://www.w3.org/2000/svg', 'use'); use.setAttribute('href', `#i-${service.icon}`); svg.append(use); mark.replaceChildren(svg); }
        button.append(mark); button.addEventListener('click', () => act('social-open', service.id));
        $('#rail-socials').append(button);
      }
    }
    document.querySelectorAll('[data-social]').forEach(button => {
      button.classList.toggle('selected', state.social.activeId === button.dataset.social);
      button.setAttribute('aria-pressed', String(state.social.activeId === button.dataset.social));
    });
    const activeTab = state.tabs.find(t => t.id === state.activeId);
    document.querySelector('.rail-control').classList.toggle('selected', state.appPanel?.route === 'control');
    const panel = state.social.panels.find(item => item.id === state.social.activeId);
    $('#social-drawer').hidden = !panel;
    if (panel) {
      $('#social-title').textContent = p.socialShortcuts.find(s => s.id === panel.id)?.name || panel.title;
      $('#social-title').title = panel.url;
      $('#social-error').hidden = !panel.error;
      $('#social-error p').textContent = panel.error || '';
      $('#social-reload').classList.toggle('spinning', panel.loading);
    }
    const sample = state.resources.sample;
    $('#rail-ram').textContent = sample.at ? `${Math.round(sample.workingSetMiB)}` : '—';
    $('#rail-cpu').textContent = sample.at ? `${sample.cpuPercent.toFixed(0)}%` : '—';
    $('.rail-resources').title = sample.at ? `RAM: ${Math.round(sample.workingSetMiB)} MiB · CPU: ${sample.cpuPercent.toFixed(1)}%` : 'Zużycie zasobów';
  }
  document.querySelectorAll('[data-rail-route]').forEach(button => button.addEventListener('click', () => act('rail-open', button.dataset.railRoute)));
  for (const name of ['close', 'reload', 'new-tab']) $(`#social-${name}`).addEventListener('click', () => act(`social-${name}`));
  $('#social-retry').addEventListener('click', () => act('social-reload'));
  api.onState(update); act('ui-state').then(update);
})();
