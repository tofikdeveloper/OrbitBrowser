(() => {
  const api=window.orbit,$=s=>document.querySelector(s),grid=$('#start-page .shortcuts'),dialog=$('#shortcut-dialog');let state,signature,editing=null,dragging=null,menuId=null;
  const act=(t,v)=>api.action(t,v);
  const patch=items=>act('preferences',{startShortcuts:items});
  const glyph=name=>{const s=document.createElementNS('http://www.w3.org/2000/svg','svg'),u=document.createElementNS('http://www.w3.org/2000/svg','use');u.setAttribute('href','#i-'+name);s.append(u);return s;};
  function closeMenu(){$('#shortcut-menu').hidden=true;menuId=null;}
  function edit(item){closeMenu();editing=item?.id||null;$('#shortcut-dialog-title').textContent=item?'Edytuj skrót':'Nowy skrót';$('#shortcut-title').value=item?.title||'';$('#shortcut-url').value=item?.url||'';$('#shortcut-save').textContent=item?'Zapisz':'Dodaj';$('#shortcut-error').textContent='';dialog.showModal();$('#shortcut-title').focus();}
  function move(id,offset){const items=[...state.preferences.startShortcuts],index=items.findIndex(i=>i.id===id),next=index+offset;if(index<0||next<0||next>=items.length)return;const[item]=items.splice(index,1);items.splice(next,0,item);closeMenu();patch(items);}
  function menu(item,anchor){const box=$('#shortcut-menu');box.replaceChildren();menuId=item.id;
    for(const[label,fn]of[['Edytuj',()=>edit(item)],['Przesuń w lewo',()=>move(item.id,-1)],['Przesuń w prawo',()=>move(item.id,1)],['Otwórz w nowej karcie',()=>{closeMenu();act('new-tab-url',item.url);}],['Usuń skrót',()=>{closeMenu();patch(state.preferences.startShortcuts.filter(i=>i.id!==item.id));}]]){const b=document.createElement('button');b.role='menuitem';b.textContent=label;b.addEventListener('click',fn);box.append(b);}
    box.hidden=false;const rect=anchor.getBoundingClientRect();box.style.left=Math.min(rect.left,innerWidth-220)+'px';box.style.top=Math.min(rect.bottom+5,innerHeight-240)+'px';box.querySelector('button').focus();
  }
  function render(){if(!state)return;const p=state.preferences,columns=Math.max(3,Math.min(8,Math.floor(((document.querySelector('#start-page .hero').clientWidth||800)-25)/107))),max=columns*p.shortcutRows-1;
    const next=JSON.stringify([p.startShortcuts,p.showShortcuts,p.shortcutRows,columns]);if(next===signature)return;signature=next;grid.replaceChildren();grid.hidden=!p.showShortcuts;
    for(const item of p.startShortcuts.slice(0,max)){
      const tile=document.createElement('div');tile.className='start-shortcut';tile.dataset.shortcut=item.id;tile.draggable=true;
      const open=document.createElement('button');open.className='shortcut-open';open.title=item.url;const mark=document.createElement('span');mark.className='start-shortcut-icon';window.OrbitFavicon?.set(mark,item.url);const name=document.createElement('span');name.className='start-shortcut-title';name.textContent=item.title;open.append(mark,name);open.addEventListener('click',()=>act('navigate',item.url));
      const more=document.createElement('button');more.className='shortcut-more';more.textContent='···';more.title='Otwórz menu';more.setAttribute('aria-label',`Menu skrótu ${item.title}`);more.setAttribute('aria-haspopup','menu');more.addEventListener('click',e=>{e.stopPropagation();menu(item,more);});tile.append(open,more);
      tile.addEventListener('contextmenu',e=>{e.preventDefault();menu(item,tile);});
      tile.addEventListener('dragstart',e=>{dragging=item.id;closeMenu();e.dataTransfer.setData('text/orbit-shortcut',item.id);e.dataTransfer.effectAllowed='move';tile.classList.add('dragging');});
      tile.addEventListener('dragend',()=>{dragging=null;document.querySelectorAll('.start-shortcut').forEach(t=>t.classList.remove('dragging','drag-over'));});
      tile.addEventListener('dragover',e=>{if(dragging&&dragging!==item.id){e.preventDefault();e.dataTransfer.dropEffect='move';tile.classList.add('drag-over');}});tile.addEventListener('dragleave',()=>tile.classList.remove('drag-over'));
      tile.addEventListener('drop',e=>{e.preventDefault();const id=e.dataTransfer.getData('text/orbit-shortcut');const items=[...state.preferences.startShortcuts],from=items.findIndex(i=>i.id===id),to=items.findIndex(i=>i.id===item.id);if(from>=0&&to>=0&&from!==to){const[moved]=items.splice(from,1);items.splice(to,0,moved);patch(items);}dragging=null;});grid.append(tile);
    }
    const add=document.createElement('button');add.className='start-shortcut add-shortcut';add.id='add-start-shortcut';add.setAttribute('aria-label','Dodaj skrót');const mark=document.createElement('span');mark.className='start-shortcut-icon';mark.append(glyph('plus'));const label=document.createElement('span');label.className='start-shortcut-title';label.textContent='Dodaj skrót';add.append(mark,label);add.disabled=p.startShortcuts.length>=32;add.addEventListener('click',()=>edit());grid.append(add);
  }
  $('#shortcut-form').addEventListener('submit',async e=>{e.preventDefault();let input=$('#shortcut-url').value.trim();if(!/^[a-z][a-z0-9+.-]*:/i.test(input))input='https://'+input;let url;
    try{url=new URL(input);if(!['http:','https:'].includes(url.protocol)||url.username||url.password||['orbit.shell','orbit.pages','orbit.assets'].includes(url.hostname)||url.href.length>2048)throw Error();}catch{$('#shortcut-error').textContent='Podaj poprawny adres HTTP lub HTTPS.';$('#shortcut-url').focus();return;}
    const title=$('#shortcut-title').value.trim();if(!title)return;const entry={id:editing||crypto.randomUUID(),title,url:url.href};let items=[...state.preferences.startShortcuts];if(editing)items=items.map(i=>i.id===editing?entry:i);else items.push(entry);await patch(items);dialog.close();
  });
  $('#shortcut-cancel').addEventListener('click',()=>dialog.close());dialog.addEventListener('click',e=>{if(e.target===dialog){const r=dialog.getBoundingClientRect();if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dialog.close();}});
  $('#customize-start').addEventListener('click',()=>act('appearance'));
  document.addEventListener('pointerdown',e=>{if(!e.target.closest('#shortcut-menu,.shortcut-more'))closeMenu();if(e.target.closest('#start-page')&&['extension-popup','tab-preview','tab-context','group-list','extension-menu','menu'].includes(state?.appPanel?.route))act('app-close');});
  document.addEventListener('keydown',e=>{if(e.key==='Escape'&&menuId){closeMenu();e.preventDefault();}});addEventListener('resize',render);api.onState(s=>{state=s;render();});act('ui-state').then(s=>{state=s;render();});
})();
