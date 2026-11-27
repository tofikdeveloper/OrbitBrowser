(() => {

  const $=s=>document.querySelector(s),api=window.orbit;
  function update(state){const p=state.protection;$('#protection-domain').textContent=p.host||'Nowa karta';$('#blocked-total').textContent=p.ads+p.trackers;$('#protection-summary').textContent=p.paused?'Ochrona wstrzymana dla tej witryny.':`${p.ads} reklam · ${p.trackers} trackerów`;$('#protection-site').textContent=p.paused?'Wznów ochronę tej witryny':'Wstrzymaj na tej witrynie';$('#protection-site').disabled=!p.host;$('.protection-emblem').classList.toggle('paused',p.paused);const list=$('#blocked-hosts');list.replaceChildren();for(const host of p.hosts||[]){const row=document.createElement('span');row.textContent=host;list.append(row);}}
  $('#protection-close').addEventListener('click',()=>api.action('app-close'));
  $('#protection-site').addEventListener('click',()=>api.action('protection-site'));
  $('#protection-reload').addEventListener('click',async()=>{await api.action('app-close');await api.action('reload');});
  document.addEventListener('keydown',e=>{if(e.key==='Escape')api.action('app-close');});
  api.onState(update);api.action('ui-state').then(update);
})();
