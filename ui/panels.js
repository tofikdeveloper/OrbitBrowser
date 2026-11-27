(() => {
  const api=window.orbit, titles={welcome:'Welcome to Orbit',updates:'Orbit updates',tools:'Narzędzia Orbit','capture-select':'Zrzut ekranu','capture-editor':'Edytor zrzutu',profiles:'Profile Orbit',control:'Orbit Control',settings:'Ustawienia',history:'Historia',downloads:'Pobrane',bookmarks:'Zakładki',extensions:'Rozszerzenia',about:'O przeglądarce',urls:'Widoki aplikacji',import:'Import danych','extension-popup':'Panel rozszerzenia',notes:'Notatki',stats:'Statystyki ochrony','screen-time':'Czas na stronach',autofill:'Adresy i autouzupełnianie',themes:'Motywy',source:'Źródło strony','site-info':'Informacje o witrynie',devkit:'Narzędzia twórcy',newtab:'Nowa karta'};

  api.onState(state=>{
    const p=state.appPanel,toolbar=document.getElementById('app-toolbar');
    toolbar.hidden=!p||!p.ready||['capture-select','capture-toast','split-picker','group-edit','translate','profile-menu','bookmark-edit','protection','menu','extension-menu','extension-popup','extension-heading','tab-preview','tab-context','group-list','appearance','omnibox','qr','site-info','tab-search','devkit','address-menu','peek','autofill-pick','bookmark-folder','bookmark-menu','nav-history','permission23','prompt25'].includes(p.route);
    document.body.classList.toggle('app-full',Boolean(p&&!p.drawer&&!['capture-select','capture-toast','split-picker','group-edit','translate','profile-menu','bookmark-edit','protection','menu','extension-menu','extension-popup','extension-heading','tab-preview','tab-context','group-list','appearance','omnibox','qr','site-info','tab-search','devkit','address-menu','peek','autofill-pick','bookmark-folder','bookmark-menu','nav-history','permission23','prompt25'].includes(p.route)));
    document.documentElement.style.setProperty('--app-width',p?`${p.drawer?p.width:innerWidth-(state.preferences.sidebarVisible?(state.experience?.metrics.rail||56):0)-(state.preferences.tabsLayout==='vertical'?216:0)}px`:'0px');
    document.documentElement.style.setProperty('--drawer-width',p?.drawer?`${p.width}px`:'0px');
    document.body.classList.toggle('extension-popup-open',p?.route==='extension-popup');
    if(p){document.getElementById('app-title').textContent=titles[p.route]||'Orbit';document.getElementById('app-subtitle').textContent=p.drawer?'ZASOBY I KARTY':'PRZEGLĄDARKA';}
  });
  document.getElementById('app-close').addEventListener('click',()=>api.action('app-close'));
})();
