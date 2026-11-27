(() => {
 const api=window.orbit;let menuSignature,previewSignature;
 const commands=[['split','Otwórz w podzielonym widoku'],['group','Dodaj do grupy kart'],['private','Otwórz w Incognito'],['window','Przenieś do nowego okna'],['new-right','Nowa karta po prawej'],['reload','Odśwież kartę'],['duplicate','Duplikuj kartę'],['pin','Przypnij kartę'],['mute','Wycisz kartę'],['freeze','Zamroź stronę'],['bookmark','Dodaj do zakładek'],['move-left','Przesuń w lewo'],['move-right','Przesuń w prawo'],['close','Zamknij kartę'],['close-right','Zamknij karty po prawej'],['close-others','Zamknij pozostałe karty'],['restore','Przywróć zamkniętą kartę']];
 api.onState(state=>{
  if(!['tab-context','tab-preview'].includes(route))return;
  const t=state.tabs.find(t=>t.id===state.contextTab);if(!t)return;
  if(route==='tab-preview'){
   document.getElementById('preview-title').textContent=t.title;document.getElementById('preview-url').textContent=t.url;
   const img=document.getElementById('preview-image'),placeholder=document.getElementById('preview-placeholder');
   img.hidden=!(t.thumbnail||t.frozen);placeholder.hidden=!img.hidden;
   const key=`${t.id}:${t.url}:${t.thumbnail}:${t.frozen}`;if(key!==previewSignature){previewSignature=key;img.src=img.hidden?'':`https://orbit.assets/memory/${t.frozen?'frozen':'tab'}-${t.id}?v=${Date.now()}`;}
   document.getElementById('preview-status').textContent=t.frozen?'Zamrożona · widok strony zwolniony':t.sleeping?'Uśpiona':t.loading?'Ładowanie…':t.thumbnail?'Zapisany podgląd':'Podgląd pojawi się po otwarciu strony';
  }else{
   const signature=JSON.stringify([t,state.canRestoreTab,state.tabs.length]);if(menuSignature===signature)return;menuSignature=signature;
   const menu=document.getElementById('tab-context-menu');menu.replaceChildren();const index=state.tabs.findIndex(x=>x.id===t.id);
   for(let[command,label]of commands){if(state.incognito&&['bookmark','private'].includes(command))continue;if(command==='pin'&&t.pinned)label='Odepnij kartę';if(command==='mute'&&t.muted)label='Włącz dźwięk karty';if(command==='freeze'&&t.frozen){command='thaw';label='Odmroź stronę';}
    const b=document.createElement('button');b.textContent=label;b.setAttribute('role','menuitem');b.dataset.tabCommand=command;
    if(['pin','bookmark','close','restore'].includes(command))b.classList.add('menu-divider');
    b.disabled=(command==='freeze'&&(t.loading||t.freezePending||t.protected||t.url.startsWith('orbit:')))||((command==='bookmark'||command==='window')&&t.url.startsWith('orbit:'))||(command==='restore'&&!state.canRestoreTab)||(command==='move-left'&&index===0)||(command==='move-right'&&index===state.tabs.length-1);
    b.addEventListener('click',()=>api.action('tab-command',{id:t.id,command}));menu.append(b);
   }
  }
 });
 document.addEventListener('keydown',e=>{if(route!=='tab-context')return;const buttons=[...document.querySelectorAll('#tab-context-menu button:not(:disabled)')];let i=buttons.indexOf(document.activeElement);if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();buttons[(i+(e.key==='ArrowDown'?1:-1)+buttons.length)%buttons.length]?.focus();}});
})();
