(() => {
  const api=window.orbit,root=document.documentElement;let announced=false;
  function update(state){
    const p=state.preferences;root.dataset.incognito=String(state.incognito);root.dataset.browserColor=p.browserColor;root.dataset.browserTheme=p.browserTheme||"custom";root.dataset.wallpaper=p.wallpaper;
    root.style.setProperty('--custom-wallpaper',`url("https://orbit.assets/memory/wallpaper?v=${window.__orbitWallpaperVersion||0}")`);
    const customize=document.getElementById('customize-start');if(customize)customize.hidden=state.tabs.find(t=>t.id===state.activeId)?.url!=='orbit://newtab'||Boolean(state.appPanel?.ready&&!['profile-menu','bookmark-edit','appearance','menu','extension-menu','extension-popup','tab-preview','tab-context','group-list'].includes(state.appPanel.route));
    if(document.body.dataset.page&&!announced){announced=true;getComputedStyle(document.body).backgroundColor;document.body.classList.add('ready');api.action('panel-ready',document.body.dataset.page);}
  }
  api.onState(update);api.action('ui-state').then(update);
})();
