(() => {

  const api=window.orbit,$=s=>document.querySelector(s);let signature;
  const act=(type,value)=>api.action(type,value);
  function update(state){
    const data=state.extensions;$('#extension-status').textContent=data.error|| (data.busy?'Pobieranie lub dodawanie rozszerzenia…':'');$('#extension-pick').disabled=!data.supported||data.busy;$('#extension-store-fetch').disabled=data.busy;$('#extension-store-fetch').textContent=data.busy?'Pobieranie…':'Pobierz ze sklepu';
    $('#extension-review').hidden=!data.preview;
    if(data.preview){
      $('#extension-name').textContent=`${data.preview.name} · ${data.preview.version||''}`;
      const box=$('#extension-permissions');box.replaceChildren();
      const source=document.createElement('span');source.className='extension-source';source.textContent=data.preview.verified?'Chrome Web Store · podpis paczki zweryfikowany':'Rozszerzenie z wybranego folderu';box.append(source);
      const labels={'<all_urls>':'Odczyt i zmiana danych na wszystkich witrynach','*://*/*':'Odczyt i zmiana danych na wszystkich witrynach',storage:'Zapisywanie danych rozszerzenia',tabs:'Dostęp do kart i ich adresów',activeTab:'Dostęp do aktywnej karty po kliknięciu',scripting:'Uruchamianie skryptów na stronach',alarms:'Zadania działające w tle',fontSettings:'Zmiana ustawień czcionek',contextMenus:'Dodawanie opcji do menu kontekstowego',downloads:'Zarządzanie pobieraniem',notifications:'Wyświetlanie powiadomień',webRequest:'Dostęp do żądań sieciowych',webNavigation:'Informacje o nawigacji',declarativeNetRequest:'Filtrowanie żądań sieciowych',unlimitedStorage:'Rozszerzone przechowywanie danych'};
      for(const text of new Set(data.preview.permissions.map(p=>labels[p]||p))){const line=document.createElement('span');line.className='permission-line';line.textContent=text;box.append(line);}
      if(!data.preview.permissions.length){const line=document.createElement('span');line.textContent='Brak dodatkowych zadeklarowanych uprawnień.';box.append(line);}
    }
    const next=JSON.stringify(data.items);if(signature===next)return;signature=next;const list=$('#extension-list');list.replaceChildren();
    if(!data.items.length){const p=document.createElement('p');p.className='section-note';p.textContent='Nie dodano jeszcze rozszerzeń.';list.append(p);}
    for(const item of data.items){const card=document.createElement('div');card.className='extension-card';card.dataset.extension=item.id;const info=document.createElement('div'),title=document.createElement('h3'),id=document.createElement('p');title.textContent=item.name;id.textContent=item.id;info.append(title,id);const controls=document.createElement('div');controls.className='extension-actions';const toggle=document.createElement('button');toggle.className='button secondary';toggle.textContent=item.enabled?'Wyłącz':'Włącz';toggle.setAttribute('aria-label',`${toggle.textContent} ${item.name}`);toggle.addEventListener('click',()=>act('extension-enable',{id:item.id,enabled:!item.enabled}));const remove=document.createElement('button');remove.className='button secondary';remove.textContent='Usuń';remove.setAttribute('aria-label',`Usuń ${item.name}`);remove.addEventListener('click',()=>act('extension-remove',{id:item.id}));controls.append(toggle,remove);card.append(info,controls);list.append(card);}
  }
  $('#extension-pick').addEventListener('click',()=>act('extension-pick'));
  $('#extension-install').addEventListener('click',()=>act('extension-install'));
  $('#extension-cancel').addEventListener('click',()=>act('extension-cancel'));
  $('#extension-store-form').addEventListener('submit',e=>{e.preventDefault();act('extension-store',$('#extension-store-url').value);});
  api.onState(update);act('extensions-list');act('ui-state').then(update);
})();
