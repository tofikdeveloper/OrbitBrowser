(options)=>{
 if(window.__orbitPageTools){window.__orbitPageTools.update(options);return;}
 let settings=options,button,host,video,observer;const originals=new Map();
 const editable='input:not([type]),input[type=text],input[type=search],input[type=url],input[type=email],textarea,[contenteditable]';
 function spelling(){
   if(settings.spellcheck){for(const [el,previous]of originals){if(el.getAttribute('spellcheck')==='false'){if(previous===null)el.removeAttribute('spellcheck');else el.setAttribute('spellcheck',previous);}}originals.clear();}
   else for(const el of document.querySelectorAll(editable)){if(!originals.has(el))originals.set(el,el.getAttribute('spellcheck'));if(el.getAttribute('spellcheck')!=='false')el.setAttribute('spellcheck','false');}
 }
 function videos(){return [...document.querySelectorAll('video')].filter(v=>v.readyState>=2&&!v.disablePictureInPicture&&v.videoWidth>0).sort((a,b)=>b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight);}
 function place(){if(!button||!video)return;const r=video.getBoundingClientRect();host.style.left=Math.max(8,Math.min(innerWidth-170,r.right-166))+'px';host.style.top=Math.max(8,r.top+12)+'px';}
 function offerPip(candidate){
   if(!settings.pip||!document.pictureInPictureEnabled)return false;
   video=candidate?.tagName==='VIDEO'&&candidate.readyState>=2?candidate:videos()[0];if(!video)return false;
   if(!host){host=document.createElement('div');host.style.cssText='position:fixed;z-index:2147483647;';const shadow=host.attachShadow({mode:'closed'});button=document.createElement('button');button.type='button';button.textContent=settings.pipLabel||'Picture in picture';button.style.cssText='font:12px Segoe UI,sans-serif;color:white;background:#202228eb;border:1px solid #ffffff55;border-radius:8px;padding:9px 13px;box-shadow:0 2px 8px #0004;cursor:pointer;';button.addEventListener('click',async()=>{try{if(document.pictureInPictureElement===video)await document.exitPictureInPicture();else await video.requestPictureInPicture();host.hidden=true;}catch{button.textContent='Film nie pozwala na PiP';}});shadow.append(button);document.documentElement.append(host);}
   button.textContent=settings.pipLabel||'Picture in picture';host.hidden=false;place();return true;
 }
 function update(next){settings=next;spelling();if(!next.pip){if(host)host.hidden=true;if(document.pictureInPictureElement)document.exitPictureInPicture().catch(()=>{});if(window.documentPictureInPicture?.window)window.documentPictureInPicture.window.close();}}
 window.__orbitPageTools={update,offerPip};
 const ready=()=>{spelling();observer=new MutationObserver(()=>{if(!settings.spellcheck){for(const el of originals.keys())if(!el.isConnected)originals.delete(el);spelling();}});observer.observe(document.documentElement,{childList:true,subtree:true});};
 if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',ready,{once:true});else ready();
 document.addEventListener('pointerover',e=>{if(e.target.tagName==='VIDEO')offerPip(e.target);});
 document.addEventListener('pointerdown',e=>{if(host&&e.target!==host&&e.target.tagName!=='VIDEO')host.hidden=true;});
 addEventListener('scroll',place,{passive:true});addEventListener('resize',place);
}
