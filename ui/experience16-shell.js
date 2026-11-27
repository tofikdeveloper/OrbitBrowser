(()=>{
 const api=window.orbit,act=(a,v)=>api.action(a,v);let current,tipSignature;
 const tips=document.createElement('aside');tips.id='orbit-tips16';tips.hidden=true;tips.setAttribute('aria-label','Get started with Orbit');
 document.querySelector('#start-page').append(tips);
 function render(s){
  current=s;const p=s.preferences,active=s.tabs.find(t=>t.id===s.activeId),welcome=s.appPanel?.route==='welcome';
  document.body.classList.toggle('onboarding16',welcome);
  if(welcome)document.querySelector('#app-toolbar').hidden=true;
  const eligible=!s.incognito&&!s.tools.streamer&&p.setupComplete&&p.showTips&&active?.url==='orbit://newtab'&&!s.appPanel;
  const visible=['default-browser','pin-taskbar'].filter(id=>!p.dismissedTips.includes(id));tips.hidden=!eligible||!visible.length;
  const signature=JSON.stringify(visible);if(signature===tipSignature)return;tipSignature=signature;tips.replaceChildren();
  for(const id of visible){const card=document.createElement('section');card.className='x16-tip';const close=document.createElement('button');close.className='x16-tip-close';close.setAttribute('aria-label','Dismiss tip');close.innerHTML='<svg><use href="#i-close"/></svg>';close.onclick=()=>act('tip-dismiss',id);const h=document.createElement('h3');h.textContent=id==='default-browser'?'A new default':'One click away';const description=document.createElement('p');description.textContent=id==='default-browser'?'Open your links in Orbit. Choose your default browser in Windows.':'Pin Orbit to the taskbar so it is always easy to find.';const button=document.createElement('button');button.className='x16-text-button';button.textContent=id==='default-browser'?'Set as default':'Show me how';button.onclick=()=>id==='default-browser'?act('default-browser'):window.OrbitPinGuide();card.append(close,h,description,button);tips.append(card);}
 }
 api.onState(render);
})();
