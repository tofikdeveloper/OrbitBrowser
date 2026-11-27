(()=>{
 const api=window.orbit;
 window.OrbitPinGuide=()=>{
  let d=document.querySelector('#pin-guide16');
  if(!d){d=document.createElement('dialog');d.id='pin-guide16';d.className='x16-dialog';d.innerHTML='<form method="dialog"><img src="https://orbit.assets/icon.png" alt="Orbit"><h2>Keep Orbit close</h2><p>With Orbit running, right-click its icon on the Windows taskbar and choose “Pin to taskbar”.</p><p>Windows lets you choose which apps stay pinned.</p><button class="button primary" value="close">Got it</button></form>';document.body.append(d);}
  window.OrbitI18n?.refresh(d);d.showModal();
 };
 api.onState(s=>{
  const version=document.querySelector('.version b');if(version)version.textContent=s.versions.orbit.split('.').slice(0,2).join('.');
  const m=s.experience?.metrics;if(!m)return;
  const root=document.documentElement;root.dataset.uiDensity=s.preferences.uiDensity;root.dataset.density=m.density;root.dataset.brandIcon=s.preferences.brandIcon;
  for(const[k,v]of Object.entries({'--tabbar-height':m.tabs,'--toolbar-height':m.toolbar,'--bookmarks-height':m.bookmarks,'--rail-size':m.rail,'--chrome-height':m.chrome}))root.style.setProperty(k,v+'px');
  const logo=s.preferences.brandIcon==='blue'?'application':s.preferences.brandIcon==='auto'?(s.dark?'dark':'light'):s.preferences.brandIcon;
  root.style.setProperty('--orbit-brand-image',`url("https://orbit.assets/branding/${logo}.png")`);
 });
})();
