(() => {
  'use strict';

  const api = window.orbit, $ = selector => document.querySelector(selector);
  let current, tabSignature, socialSignature, lastSample = 0;
  const ramHistory = [], cpuHistory = [];
  const act = (type, value) => api.action(type, value).then(state => { if (state) update(state); return state; }).catch(() => {});
  function node(tag, cls, text) { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; }
  function icon(name) { const e = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), use = document.createElementNS('http://www.w3.org/2000/svg', 'use'); use.setAttribute('href', `#i-${name}`); e.append(use); return e; }
  function actionButton(label, name, callback, disabled = false) { const button = node('button', 'task-action'); button.title = label; button.setAttribute('aria-label', label); button.disabled = disabled; button.append(icon(name)); button.addEventListener('click', event => { event.stopPropagation(); callback(); }); return button; }
  function host(url) { try { return new URL(url).hostname; } catch { return url; } }
  function draw(target, values, ceiling) { const max = Math.max(ceiling, ...values, 1); const points = values.map((v, i) => `${i ? 'L' : 'M'}${(i / Math.max(values.length - 1, 1) * 126 + 2).toFixed(1)},${(39 - v / max * 34).toFixed(1)}`); $(target).setAttribute('d', points.join(' ')); }
  function range(id, output, value, suffix) { const input = $(id); if (document.activeElement !== input) { input.value = value; $(output).textContent = `${value}${suffix}`; } const percent = (Number(input.value) - Number(input.min)) / (Number(input.max) - Number(input.min)) * 100; input.style.setProperty('--range-fill', `${percent}%`); }
  function renderTabs(state) {
    const signature = JSON.stringify([state.activeId, state.tabs]); if (signature === tabSignature) return; tabSignature = signature;
    const list = $('#control-tabs'); list.replaceChildren();
    $('#tab-summary').textContent = `${state.tabs.length} kart · ${state.tabs.filter(t => !t.discarded).length} w pamięci · ${state.tabs.filter(t => t.sleeping).length} uśpionych`;
    for (const tab of state.tabs) {
      const active = tab.id === state.activeId, row = node('div', 'task-row'); row.dataset.tab = String(tab.id);
      const badge = node('span', 'task-icon'); badge.append(icon(tab.url.startsWith('orbit:') ? 'orbit' : 'globe'));
      const info = node('button', 'task-info'); info.title = 'Przejdź do karty'; info.append(node('span', 'task-title', tab.title), node('span', 'task-host', tab.url.startsWith('orbit:') ? tab.url : host(tab.url))); info.addEventListener('click', () => act('select-tab', tab.id));
      const status = active ? 'Bieżąca' : tab.discarded ? 'Zwolniona' : tab.formProtected ? 'Formularz' : tab.sleeping ? 'Uśpiona' : tab.loading ? 'Ładowanie' : 'W tle';
      const stateLabel = node('span', `task-state ${active ? 'current' : ''}`, status);
      const controls = node('span', 'task-actions');
      const protect = actionButton(tab.protected ? 'Wyłącz ochronę karty' : 'Chroń kartę', 'shield', () => act('tab-protect', tab.id)); protect.setAttribute('aria-pressed', String(tab.protected));
      controls.append(protect, actionButton('Uśpij kartę', 'moon', () => act('tab-sleep', tab.id), active || tab.sleeping || tab.discarded || tab.protected || tab.loading), actionButton('Zwolnij pamięć karty', 'ram', () => act('tab-discard', tab.id), active || tab.discarded || tab.protected || tab.formProtected || tab.loading), actionButton('Zamknij kartę', 'close', () => act('close-tab', tab.id)));
      row.append(badge, info, stateLabel, controls); list.append(row);
    }
  }
  function renderSocials(state) {
    const signature = JSON.stringify([state.preferences.socialShortcuts, state.social.activeId, state.social.panels.map(p => p.id)]); if (signature === socialSignature) return; socialSignature = signature;
    $('#control-socials').replaceChildren(); $('#social-count').textContent = `${state.preferences.socialShortcuts.length} / 8 skrótów`;
    for (const service of state.preferences.socialShortcuts) {
      const row = node('div', 'service-row'), mark = node('span', `service-mark ${service.icon}`, { messenger: 'M', discord: 'D', whatsapp: 'W', telegram: 'T', spotify: 'S' }[service.icon] || '↗');
      if (service.icon !== 'globe') mark.replaceChildren(icon(service.icon));
      const body = node('button', 'task-info'); body.append(node('span', 'task-title', service.name), node('span', 'task-host', host(service.url))); body.addEventListener('click', () => act('social-open', service.id));
      const cached = state.social.panels.some(p => p.id === service.id), active = state.social.activeId === service.id;
      const status = node('span', 'service-status', active ? 'Otwarty' : cached ? 'W tle' : 'Na żądanie');
      const controls = node('span', 'task-actions'); controls.append(actionButton('Otwórz panel', 'chat', () => act('social-open', service.id)), actionButton('Zwolnij panel', 'ram', () => act('social-release', service.id), !cached), actionButton(`Usuń skrót ${service.name}`, 'close', () => act('preferences', { socialShortcuts: current.preferences.socialShortcuts.filter(s => s.id !== service.id) })));
      row.append(mark, body, status, controls); $('#control-socials').append(row);
    }
  }
  function update(state) {
    current = state; const p = state.preferences, sample = state.resources.sample, cpu = state.resources.cpu;
    $('#memory-value').textContent = sample.at ? Math.round(sample.workingSetMiB).toLocaleString(window.OrbitI18n?.locale||'en-US') : '—';
    $('#cpu-value').textContent = sample.at ? sample.engineCpuPercent.toFixed(1) : '—';
    $('#memory-details').textContent = sample.at ? `${sample.processCount} procesów · przydzielona ${Math.round(sample.privateMiB).toLocaleString(window.OrbitI18n?.locale||'en-US')} MiB` : 'Łącznie z procesami WebView2';
    $('#cpu-details').textContent = sample.at ? `Cały procesor · Orbit łącznie ${sample.cpuPercent.toFixed(1)}%` : 'Udział w mocy całego procesora';
    const memory = sample.workingSetMiB;
    const over = p.ramBudgetEnabled && memory > p.ramBudgetMiB;
    $('#memory-state').textContent = !sample.at ? 'Pomiar…' : !sample.complete ? 'Pomiar częściowy' : state.resources.ram.active ? `Limit ${state.resources.ram.limitMiB} MiB` : p.ramBudgetEnabled ? 'Limit nieaktywny' : 'Bez limitu';
    $('#memory-state').classList.toggle('over-budget', over);
    $('#cpu-state').textContent = cpu.active ? `Limit ${cpu.percent}%` : p.cpuLimitEnabled ? 'Limit nieaktywny' : 'Bez limitu';
    $('#cpu-state').classList.toggle('applied', cpu.active);
    $('#cpu-limit-status').textContent = cpu.active ? `Limit Windows aktywny dla ${cpu.managedProcesses} procesów silnika.` : p.cpuLimitEnabled && cpu.error ? 'Windows nie zastosował limitu w tej sesji. Ograniczanie jest wyłączone.' : 'Niski limit może spowolnić strony i komunikatory.';
    $('#cpu-limit-status').title = p.cpuLimitEnabled ? cpu.error || '' : '';
    $('#ram-limit-status').textContent = state.resources.ram.active ? `Windows: twardy limit ${state.resources.ram.limitMiB} MiB. Wyczerpanie pamięci może zatrzymać stronę.` : p.ramBudgetEnabled ? state.resources.ram.error || 'Limit nieaktywny.' : 'Windows odrzuca przydziały ponad limit. Wyczerpanie pamięci może zatrzymać stronę.';
    range('#ram-limit', '#ram-limit-label', p.ramBudgetMiB, ' MiB'); range('#cpu-limit', '#cpu-limit-label', p.cpuLimitPercent, '%');
    $('.memory-card').classList.toggle('limiter-on', state.resources.ram.active); $('.cpu-card').classList.toggle('limiter-on', cpu.active);
    document.querySelectorAll('[data-quick-theme]').forEach(button => button.setAttribute('aria-pressed', String(button.dataset.quickTheme === p.theme)));
    document.querySelectorAll('[data-quick-accent]').forEach(button => button.setAttribute('aria-pressed', String(button.dataset.quickAccent === p.accent)));
    if (sample.at && sample.at !== lastSample) { lastSample = sample.at; ramHistory.push(memory); cpuHistory.push(sample.engineCpuPercent); if (ramHistory.length > 32) { ramHistory.shift(); cpuHistory.shift(); } draw('#ram-spark', ramHistory, p.ramBudgetEnabled ? p.ramBudgetMiB : 512); draw('#cpu-spark', cpuHistory, p.cpuLimitEnabled ? p.cpuLimitPercent : 10); }
    renderTabs(state); renderSocials(state);
  }
  for (const [id, output, pref, suffix] of [['#ram-limit', '#ram-limit-label', 'ramBudgetMiB', ' MiB'], ['#cpu-limit', '#cpu-limit-label', 'cpuLimitPercent', '%']]) {
    $(id).addEventListener('input', () => { $(output).textContent = `${$(id).value}${suffix}`; range(id, output, Number($(id).value), suffix); });
    $(id).addEventListener('change', () => act('preferences', { [pref]: Number($(id).value) }));
  }
  $('#limits-off').addEventListener('click', () => act('limits-off'));
  $('#sleep-background').addEventListener('click', () => act('sleep-background'));
  document.querySelectorAll('[data-quick-theme]').forEach(button => button.addEventListener('click', () => act('preferences', { theme: button.dataset.quickTheme })));
  document.querySelectorAll('[data-quick-accent]').forEach(button => button.addEventListener('click', () => act('preferences', { accent: button.dataset.quickAccent })));
  $('#social-add-form').addEventListener('submit', async event => {
    event.preventDefault(); if (current.preferences.socialShortcuts.length >= 8) { $('#social-add-status').textContent = 'Możesz mieć maksymalnie osiem skrótów.'; return; }
    const name = $('#social-name').value.trim(), address = $('#social-url').value.trim(); let url;
    try { url = new URL(address); if (url.protocol !== 'https:' && !['localhost', '127.0.0.1'].includes(url.hostname)) throw new Error(); if (url.username || url.password) throw new Error(); } catch { $('#social-add-status').textContent = 'Podaj poprawny adres HTTPS bez danych logowania.'; return; }
    const id = crypto.randomUUID(), iconName = url.hostname === 'discord.com' ? 'discord' : url.hostname === 'www.facebook.com' ? 'messenger' : url.hostname === 'web.whatsapp.com' ? 'whatsapp' : url.hostname === 'web.telegram.org' ? 'telegram' : url.hostname === 'open.spotify.com' ? 'spotify' : 'globe';
    const result = await act('preferences', { socialShortcuts: [...current.preferences.socialShortcuts, { id, name, url: url.href, icon: iconName }] });
    if (result?.preferences.socialShortcuts.some(s => s.id === id)) { $('#social-name').value = ''; $('#social-url').value = ''; $('#social-add-status').textContent = 'Dodano skrót. Znajdziesz go także na lewym pasku.'; }
    else $('#social-add-status').textContent = 'Nie udało się dodać tego adresu. Użyj publicznego adresu HTTPS.';
  });
  api.onState(update); act('ui-state');
})();
