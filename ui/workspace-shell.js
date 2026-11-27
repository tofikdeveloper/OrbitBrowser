(() => {
  const api=window.orbit, box=document.getElementById('pinned-extensions');let signature;
  api.onState(state=>{
    const items=state.preferences.pinnedExtensions.map(id=>state.extensions.items.find(e=>e.id===id&&e.enabled)).filter(Boolean),next=JSON.stringify(items);
    if(next!==signature){signature=next;box.replaceChildren();for(const item of items){
      const button=document.createElement('button');button.className='icon-button pinned-extension';button.title=item.name;button.setAttribute('aria-label',`Otwórz ${item.name}`);button.dataset.extensionId=item.id;
      if(item.icon){const img=document.createElement('img');img.src=item.icon;img.alt='';button.append(img);}else{const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'),use=document.createElementNS('http://www.w3.org/2000/svg','use');use.setAttribute('href','#i-puzzle');svg.append(use);button.append(svg);}
      button.addEventListener('click',()=>api.action('extension-open',item.id));box.append(button);
    }}
    for(const button of document.querySelectorAll('[data-rail-route]'))button.classList.toggle('selected',button.dataset.railRoute===`orbit://${state.appPanel?.route}`);
    document.getElementById('menu').setAttribute('aria-expanded',String(state.appPanel?.route==='menu'));
    document.getElementById('extensions').setAttribute('aria-expanded',String(state.appPanel?.route==='extension-menu'));
    const ram=document.getElementById('rail-ram'),sample=state.resources.sample;
    if(sample.at&&!sample.complete)ram.textContent='—';
    document.querySelector('.rail-resources').title=sample.complete?`RAM fizyczna: ${Math.round(sample.workingSetMiB)} MiB · ${sample.processCount} procesów Orbit i WebView2\nPamięć zadeklarowana: ${Math.round(sample.privateMiB)} MiB`: `Trwa zbieranie pomiaru (${sample.processCount}/${sample.expectedProcessCount} procesów)`;
  });
})();
