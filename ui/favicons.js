(()=>{
 const api=window.orbit;let cache={},lastCache,lastView;
 const symbols={globe:'<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c5 5 5 13 0 18-5-5-5-13 0-18Z"/>',compass:'<circle cx="12" cy="12" r="9"/><path d="m16 8-3 5-5 3 3-5 5-3Z"/>',leaf:'<path d="M20 3C9 2 3 7 5 15c1 4 7 6 11 2 4-4 4-10 4-14Z M4 21 15 10"/>',sun:'<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1"/>',code:'<path d="m8 6-6 6 6 6m8-12 6 6-6 6m-3-15-2 18"/>'};for(const[name,path]of Object.entries(symbols)){if(!document.getElementById('i-'+name)){const symbol=document.createElementNS('http://www.w3.org/2000/svg','symbol');symbol.id='i-'+name;symbol.setAttribute('viewBox','0 0 24 24');symbol.innerHTML=path;document.querySelector('.symbols defs').append(symbol);}}
 const glyph=(internal,mark='orbit')=>`<svg aria-hidden="true"><use href="#i-${internal?mark:'globe'}"/></svg>`;
 function paint(node,url,native){
  node.dataset.faviconUrl=url||'';if(native)node.dataset.faviconNative=native;else delete node.dataset.faviconNative;
  let site='',internal=true;try{const u=new URL(url);if(['http:','https:'].includes(u.protocol)&&!['orbit.shell','orbit.pages','orbit.assets'].includes(u.hostname)){site=u.origin;internal=false;}}catch{}
  const src=native||cache[site];let img=node.querySelector('img');
  if(!node.dataset.faviconReady){node.dataset.faviconReady='true';node.classList.add('favicon-mark');node.innerHTML=glyph(internal,node.dataset.faviconInternal);img=document.createElement('img');img.alt='';img.hidden=true;img.draggable=false;if(node.classList.contains('record-icon'))img.loading='lazy';img.decoding='async';img.onload=()=>{img.hidden=false;img.style.opacity='1';node.querySelector('svg').toggleAttribute('hidden',true);};img.onerror=()=>{img.hidden=true;node.querySelector('svg').toggleAttribute('hidden',false);};node.append(img);}
  node.querySelector('use').setAttribute('href',`#i-${internal?(node.dataset.faviconInternal||'orbit'):'globe'}`);
  if(src?.startsWith('https://orbit.assets/memory/favicon-')){if(img.getAttribute('src')!==src){img.hidden=false;img.style.opacity='0';node.querySelector('svg').toggleAttribute('hidden',false);img.src=src;}}
  else{img.removeAttribute('src');img.hidden=true;node.querySelector('svg').toggleAttribute('hidden',false);}
 }
 window.OrbitFavicon={set:paint};function update(s){const value=JSON.stringify(s.favicons||{}),view=`${s.activeId}:${s.tabs.find(t=>t.id===s.activeId)?.url}:${s.appPanel?.route}:${s.appPanel?.ready}`;const changed=value!==lastCache,switched=view!==lastView;cache=s.favicons||{};lastCache=value;lastView=view;if(!changed&&!switched)return;queueMicrotask(()=>{const nodes=changed?document.querySelectorAll('[data-favicon-url]'):location.origin==='https://orbit.shell'?document.querySelectorAll('#start-page [data-favicon-url],#bookmarks [data-favicon-url]'):[];for(const n of nodes)if(!n.closest('[hidden]'))paint(n,n.dataset.faviconUrl,n.dataset.faviconNative);});}
 api.onState(update);api.action('ui-state').then(update);
})();
