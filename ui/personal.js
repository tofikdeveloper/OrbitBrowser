(() => {
  const api=window.orbit,$=s=>document.querySelector(s);let state,tab='colors';const act=(t,v)=>api.action(t,v);
  const palettes=[['neutral','Grafit'],['indigo','Indygo'],['plum','Śliwka'],['forest','Las'],['copper','Miedź'],['ocean','Ocean']];
  const wallpapers=[['none','Bez tapety','colors'],['sky','Błękit','colors'],['sand','Piasek','colors'],['lavender','Lawenda','colors'],['orion','Mgławica Oriona','space'],['galaxy','Centrum Galaktyki','space'],['earth','Ziemia z orbity','space'],['moon','Księżyc','space']];
  const credits={orion:['PIA25434','ESA/NASA/JPL-Caltech'],galaxy:['PIA03654','NASA/JPL-Caltech'],earth:['s134e010062','NASA'],moon:['iss008e08950','NASA']};
  {$('#extension-popup-close').addEventListener('click',()=>act('app-close'));}
  function wallpaperGrid(){const grid=$('#wallpaper-grid');grid.replaceChildren();for(const[id,label,group]of wallpapers.filter(w=>w[2]===tab)){const b=document.createElement('button');b.className='wallpaper-choice '+id;b.dataset.wallpaper=id;b.setAttribute('aria-label',label);b.title=label;if(group==='space'){const img=document.createElement('img');img.src=`https://orbit.assets/wallpapers/${id}.jpg`;img.alt='';b.append(img);}const span=document.createElement('span');span.textContent=label;b.append(span);b.addEventListener('click',()=>act('preferences',{wallpaper:id}));grid.append(b);}if(state)update(state);}
  {
$('#appearance-close').addEventListener('click',()=>act('app-close'));
    for(const[id,label]of palettes){const b=document.createElement('button');b.className='browser-color '+id;b.dataset.browserColor=id;b.title=label;b.setAttribute('aria-label',label);b.addEventListener('click',()=>act('preferences',{browserColor:id}));$('#browser-colors').append(b);}
    document.querySelectorAll('[data-wallpaper-tab]').forEach(b=>b.addEventListener('click',()=>{tab=b.dataset.wallpaperTab;wallpaperGrid();}));
    $('#wallpaper-upload').addEventListener('click',()=>act('wallpaper-pick'));$('#wallpaper-custom').addEventListener('click',()=>act('preferences',{wallpaper:'custom'}));
    $('#appearance-mode').addEventListener('change',()=>act('preferences',{theme:$('#appearance-mode').value}));$('#shortcut-rows').addEventListener('change',()=>act('preferences',{shortcutRows:Number($('#shortcut-rows').value)}));$('#shortcuts-toggle').addEventListener('click',()=>act('preferences',{showShortcuts:!state.preferences.showShortcuts}));wallpaperGrid();
  }
  {
    const promo=$('#general .import-promo');promo?.querySelector('h3')?.replaceChildren(document.createTextNode('Import danych'));if(promo)promo.querySelector('p').textContent='Przenieś zakładki, historię i dostępne dane sesji witryn.';
    $('#general h2').textContent='Ogólne';$('#appearance .card-intro p').textContent='Wybierz tryb wyświetlania.';
    const link=document.createElement('a');link.href='orbit://appearance';link.className='appearance-settings-link';link.textContent='Kolory przeglądarki i tapety →';$('#appearance .settings-card').append(link);
  }
  {$('#page-control h1').textContent='Orbit Control';$('#page-control .page-lead').textContent='Zużycie zasobów i otwarte karty.';}
  {
    $('#page-import h1').textContent='Import danych';const intro=document.createElement('div');intro.className='import-visual';intro.innerHTML='<svg viewBox="0 0 160 50" aria-hidden="true"><rect x="2" y="6" width="48" height="36" rx="7"/><path d="M2 16h48M12 11h.1M18 11h.1M68 24h24m-7-7 7 7-7 7"/><circle cx="131" cy="25" r="10"/><ellipse cx="131" cy="25" rx="22" ry="9" transform="rotate(-35 131 25)"/></svg>';$('#page-import h1').before(intro);
  }
  function update(s){state=s;const p=s.preferences;
    if(route==='extension-heading')$('#extension-popup-title').textContent=s.extensions.items.find(e=>e.id===s.appPanel?.extensionId)?.name||'Rozszerzenie';
    if(route==='appearance'){
      $('#wallpaper-custom').hidden=p.wallpaper!=='custom';
      document.querySelectorAll('[data-browser-color]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.browserColor===p.browserColor)));document.querySelectorAll('[data-wallpaper]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.wallpaper===p.wallpaper)));document.querySelectorAll('[data-wallpaper-tab]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.wallpaperTab===tab)));$('#appearance-mode').value=p.theme;$('#shortcut-rows').value=p.shortcutRows;$('#shortcuts-toggle').setAttribute('aria-checked',String(p.showShortcuts));const credit=credits[p.wallpaper];$('#wallpaper-credit').replaceChildren();if(credit){const link=document.createElement('a');link.href=`https://images.nasa.gov/details/${credit[0]}`;link.textContent=`Zdjęcie: ${credit[1]}`;link.addEventListener('click',e=>{e.preventDefault();act('new-tab-url',link.href);});$('#wallpaper-credit').append(link);}
    }
    if(route==='extension-menu')for(const item of s.extensions.items){const row=document.querySelector(`#extension-menu-list [data-extension="${item.id}"]`);if(!row)continue;row.querySelector('.extension-state-toggle')?.remove();const b=document.createElement('button');b.className='extension-state-toggle';b.setAttribute('aria-label',`${item.enabled?'Wyłącz':'Włącz'} ${item.name}`);b.setAttribute('role','switch');b.setAttribute('aria-checked',String(item.enabled));b.title=item.enabled?'Wyłącz rozszerzenie':'Włącz rozszerzenie';b.disabled=s.extensions.busy;b.addEventListener('click',()=>act('extension-enable',{id:item.id,enabled:!item.enabled}));row.append(b);}
    if(route==='extensions')document.querySelectorAll('.extension-actions button').forEach(b=>b.disabled=s.extensions.busy);
  }
  api.onState(update);act('ui-state').then(update);
})();
