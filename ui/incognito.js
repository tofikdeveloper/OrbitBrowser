(() => {
 const api=window.orbit,root=document.documentElement;let initialized=false;
 api.onState(state=>{
  root.dataset.incognito=String(state.incognito);
  if(!state.incognito||initialized)return;initialized=true;
  document.title='Orbit Incognito';
  const heading=document.createElement('div');heading.id='incognito-heading';
  heading.innerHTML='<svg viewBox="0 0 64 64" aria-hidden="true"><path d="M7 32s9-16 25-16 25 16 25 16-9 16-25 16S7 32 7 32Z"/><circle cx="32" cy="32" r="8"/><path d="m21 10-3-4m25 4 3-4M32 7V3"/></svg><h1>Orbit Incognito</h1><p>Ta sesja jest oddzielona od Twojego zwykłego profilu.<br>Po zamknięciu nie zachowamy historii, plików cookie ani danych witryn.</p>';
  document.querySelector('.hero').prepend(heading);
  const note=document.createElement('p');note.id='incognito-note';note.textContent='Incognito nie ukrywa aktywności przed witrynami ani dostawcą internetu. Pobrane pliki pozostają na dysku.';document.getElementById('search-form').after(note);
  const stars=document.createElement('div');stars.className='title-stars';stars.setAttribute('aria-hidden','true');
  for(let i=0;i<24;i++){const dot=document.createElement('i');dot.style.setProperty('--x',`${(i*37.27+7)%100}%`);dot.style.setProperty('--y',`${(i*19.41+13)%92}%`);dot.style.setProperty('--duration',`${2.8+i%5*.7}s`);dot.style.setProperty('--delay',`${-i*.43}s`);dot.style.setProperty('--size',i%7===0?'2px':'1px');stars.append(dot);}
  document.getElementById('chrome').prepend(stars);
  const badge=document.createElement('button');badge.id='private-indicator';badge.title='Zamknij Incognito i wróć do zwykłego Orbit';badge.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/></svg><span>Incognito</span>';badge.addEventListener('click',()=>api.action('close'));document.getElementById('menu').before(badge);
 });
})();
