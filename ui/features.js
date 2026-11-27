(() => {
  const api=window.orbit,$=s=>document.querySelector(s);let current,signature;
  const act=(type,value)=>api.action(type,value);
  const bytes=n=>n>=1048576?`${(n/1048576).toLocaleString(window.OrbitI18n?.locale||'en-US',{maximumFractionDigits:1})} MB`:`${Math.round(n/1024)} KB`;
  function update(state){
    current=state;const p=state.protection,total=p.ads+p.trackers;$('#protection-count').hidden=!total;$('#protection-count').textContent=total>99?'99+':total;$('#protection').classList.toggle('protection-active',p.active);$('#protection').setAttribute('aria-expanded',String(state.appPanel?.route==='protection'));$('#protection').title=p.paused?'Ochrona wstrzymana dla tej witryny':`Ochrona · ${total} zablokowanych żądań`;
    $('#download-shelf').hidden=!state.downloadShelf;$('#download-ambient').hidden=!state.downloading;$('#downloads').classList.toggle('receiving',state.downloading);document.body.classList.toggle('downloading',state.downloading);document.documentElement.style.setProperty('--shelf-height',state.downloadShelf?'76px':'0px');document.documentElement.style.setProperty('--download-edge','0px');
    const tab=state.tabs.find(t=>t.id===state.activeId),store=Boolean(tab&&/^https:\/\/(chromewebstore\.google\.com|chrome\.google\.com)\/.*[a-p]{32}(?:[/?#]|$)/.test(tab.url));$('#store-install-current').hidden=!store;
    const records=state.downloads.slice(0,3),next=JSON.stringify(records);if(signature===next)return;signature=next;const items=$('#shelf-items');items.replaceChildren();
    for(const item of records){const card=document.createElement('div');card.className=`shelf-download ${item.status}`;card.dataset.download=item.id;const mark=document.createElement('span');mark.className='file-mark';mark.textContent=item.status==='completed'?'✓':'↓';const info=document.createElement('div');info.className='shelf-info';const name=document.createElement('strong');name.textContent=item.name;name.title=item.name;const detail=document.createElement('span');detail.textContent=item.status==='completed'?`Gotowe · ${bytes(item.received)}`:item.status==='progressing'?`${bytes(item.received)}${item.size>0?' z '+bytes(item.size):''}`:item.status==='cancelled'?'Anulowano':'Przerwano';const progress=document.createElement('progress');progress.max=Math.max(item.size,1);if(item.size>0)progress.value=item.received;progress.setAttribute('aria-label',`Postęp: ${item.name}`);info.append(name,detail);if(item.status==='progressing')info.append(progress);const action=document.createElement('button');action.className='shelf-action';action.title=item.status==='progressing'?'Anuluj pobieranie':'Pokaż w folderze';action.setAttribute('aria-label',action.title);action.textContent=item.status==='progressing'?'×':'↗';action.addEventListener('click',()=>act(item.status==='progressing'?'download-cancel':'download-reveal',item.id));card.append(mark,info,action);items.append(card);}
  }
  $('#protection').addEventListener('click',()=>act('protection'));
  $('#extensions').addEventListener('click',()=>act('extensions-menu'));
  for(const id of ['downloads','download-list-open'])$(`#${id}`).addEventListener('click',()=>act('navigate','orbit://downloads'));
  $('#download-shelf-close').addEventListener('click',()=>act('downloads-hide'));
  $('#store-install-current').addEventListener('click',async()=>{const url=current.tabs.find(t=>t.id===current.activeId)?.url;await act('navigate','orbit://extensions');await act('extension-store',url);});
  document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!document.querySelector('dialog[open]')&&current?.appPanel)act('app-close');});
  api.onState(update);act('ui-state').then(update);
})();
