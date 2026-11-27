(() => {
  const api=window.orbit;let hoverTimer,hoverId,wasFrozen=false,signature;
  const act=(t,v)=>api.action(t,v);
  window.installTabTools=(element,id)=>{
    if(element.dataset.tools)return;element.dataset.tools='true';
    const show=()=>{const r=element.getBoundingClientRect();act('tab-preview',{id,x:r.x,y:r.bottom+6});};
    element.addEventListener('pointerenter',()=>{clearTimeout(hoverTimer);hoverId=id;hoverTimer=setTimeout(show,400);});
    element.addEventListener('pointerleave',()=>{clearTimeout(hoverTimer);if(hoverId===id){hoverId=null;act('tab-preview-hide');}});
    element.addEventListener('contextmenu',e=>{e.preventDefault();clearTimeout(hoverTimer);act('tab-context',{id,x:e.clientX,y:e.clientY});});
    element.addEventListener('keydown',e=>{if((e.shiftKey&&e.key==='F10')||e.key==='ContextMenu'){e.preventDefault();const r=element.getBoundingClientRect();act('tab-context',{id,x:r.x,y:r.bottom+6});}});
    element.addEventListener('pointerdown',()=>{clearTimeout(hoverTimer);act('tab-preview-hide');});
  };
  const frost=document.createElement('section');frost.id='frozen-page';frost.hidden=true;
  frost.innerHTML='<img alt=""><div class="frost-glass"></div><canvas class="ice-crystals" aria-hidden="true"></canvas><div class="frozen-message"><div class="frozen-flake" aria-hidden="true"><svg viewBox="0 0 48 48"><g><path d="M24 4v40M6.7 14l34.6 20M6.7 34l34.6-20"/><path d="M24 10l-4-4M24 10l4-4M24 38l-4 4M24 38l4 4M11.9 17l-5.5-1.5M11.9 17l-1.5-5.5M36.1 31l5.5 1.5M36.1 31l1.5 5.5M11.9 31l-1.5 5.5M11.9 31l-5.5 1.5M36.1 17l1.5-5.5M36.1 17l5.5-1.5"/></g></svg></div><h1>Karta zamrożona</h1><p>Strona nie zużywa teraz pamięci ani procesora.</p><button id="thaw-tab"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v3M12 18v3M4.2 7.5l2.6 1.5M17.2 15l2.6 1.5M4.2 16.5l2.6-1.5M17.2 9l2.6-1.5"/><circle cx="12" cy="12" r="3.2"/></svg><span>Odmroź</span></button></div>';
  frost.querySelector('img').addEventListener('error',e=>{e.target.hidden=true;});frost.querySelector('img').addEventListener('load',e=>{e.target.hidden=false;});
  frost.querySelector('button').addEventListener('click',()=>act('thaw-tab'));document.body.append(frost);
  for(const direction of ['n','s','e','w','ne','nw','se','sw']){
    const edge=document.createElement('div');edge.className=`resize-edge resize-${direction}`;let gesture=false,queued=false,point;
    edge.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();gesture=true;edge.setPointerCapture(e.pointerId);act('resize-start',{edge:direction,x:e.screenX,y:e.screenY});});
    edge.addEventListener('pointermove',e=>{if(!gesture)return;point={x:e.screenX,y:e.screenY};if(!queued){queued=true;requestAnimationFrame(()=>{queued=false;if(gesture)act('resize-move',point);});}});
    const finish=e=>{if(!gesture)return;gesture=false;act('resize-end',{x:e.screenX,y:e.screenY});if(edge.hasPointerCapture(e.pointerId))edge.releasePointerCapture(e.pointerId);};
    edge.addEventListener('pointerup',finish);edge.addEventListener('pointercancel',finish);document.body.append(edge);
  }
  document.addEventListener('wheel',e=>{if(e.ctrlKey&&e.deltaY){e.preventDefault();act(e.deltaY<0?'zoom-in':'zoom-out');}},{passive:false});
  document.addEventListener('keydown',e=>{if(e.key==='Escape')act('tab-preview-hide');});
  api.onState(s=>{
    document.querySelectorAll('#tabs>.tab').forEach(el=>window.installTabTools(el,Number(el.dataset.id)));
    document.body.classList.toggle('window-maximized',s.maximized);
    const tab=s.tabs.find(t=>t.id===s.activeId);if(!tab)return;
    const panel=s.appPanel,covered=panel?.ready&&!panel.drawer&&!['capture-select','capture-toast','split-picker','group-edit','translate','profile-menu','bookmark-edit','appearance','menu','extension-menu','extension-popup','extension-heading','protection','tab-preview','tab-context','omnibox','qr','site-info','tab-search','devkit','address-menu'].includes(panel.route);
    const visible=(tab.frozen||tab.thawing)&&!covered;
    frost.hidden=!visible;
    frost.style.left=`${(s.preferences.sidebarVisible?56:0)+(s.preferences.tabsLayout==='vertical'?216:0)+(panel?.drawer?panel.width:0)+(s.social.activeId?s.social.width:0)}px`;
    frost.style.top=`${s.preferences.showBookmarks?124:92}px`;
    frost.style.bottom=s.downloadShelf?'76px':'4px';
    frost.classList.toggle('thawing',tab.thawing);frost.querySelector('button').disabled=tab.thawing;
    const tr=x=>window.OrbitI18n?.t(x)||x;frost.querySelector('#thaw-tab span').textContent=tr(tab.thawing?'Wczytywanie strony…':'Odmroź');
    const next=`${tab.id}:${tab.frozen}`;if(visible&&signature!==next){signature=next;frost.querySelector('img').src=`https://orbit.assets/memory/frozen-${tab.id}?v=${Date.now()}`;}
    if(visible&&!wasFrozen)window.OrbitFrost?.freeze(frost,motionEnabled()&&!tab.thawing);if(!visible)window.OrbitFrost?.stop();wasFrozen=visible;
  });
})();
