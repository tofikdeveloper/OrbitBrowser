(()=>{
 const api=window.orbit,act=(a,v)=>api.action(a,v);let current,drag;
 const rail=document.createElement('section');rail.id='devtools-rail';rail.hidden=true;rail.setAttribute('aria-label','Narzędzia deweloperskie strony');
 rail.innerHTML='<header><strong>DevTools</strong><span id="devtools-target"></span><button id="devtools-close" title="Zamknij narzędzia" aria-label="Zamknij narzędzia"><svg><use href="#i-close"/></svg></button></header><div id="devtools-resizer" tabindex="0" role="separator" aria-label="Szerokość narzędzi deweloperskich" aria-orientation="vertical"></div>';
 document.body.append(rail);const resize=rail.querySelector('#devtools-resizer');
 rail.querySelector('#devtools-close').onclick=()=>act('devtools-close');
 resize.onpointerdown=e=>{if(e.button!==0)return;drag={x:e.clientX,width:current?.tools.inspector.width||450};resize.setPointerCapture(e.pointerId);};
 resize.onpointermove=e=>{if(drag)act('devtools-width',drag.width+drag.x-e.clientX);};
 resize.onpointerup=resize.onpointercancel=e=>{drag=null;if(resize.hasPointerCapture(e.pointerId))resize.releasePointerCapture(e.pointerId);};
 resize.ondblclick=()=>act('devtools-width',450);
 resize.onkeydown=e=>{if(!['ArrowLeft','ArrowRight','Home'].includes(e.key))return;e.preventDefault();act('devtools-width',e.key==='Home'?450:(current?.tools.inspector.width||450)+(e.key==='ArrowLeft'?24:-24));};
 api.onState(s=>{current=s;const dock=s.tools.inspector;rail.hidden=!dock?.open;rail.style.top=((s.experience?.metrics.chrome||(s.preferences.showBookmarks?124:92))+(s.tools.split?32:0)+(s.maximized?0:4))+'px';document.documentElement.style.setProperty('--devtools-width',(dock?.width||0)+'px');const tab=s.tabs.find(t=>t.id===dock?.tabId);rail.querySelector('#devtools-target').textContent=dock?.pending?'Otwieranie…':tab?.title||'';resize.setAttribute('aria-valuenow',Math.round(dock?.width||450));});
})();
