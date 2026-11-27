(active, motion) => {
  if (window.top !== window || !document.documentElement) return;
  const id = 'orbit-download-glow', previous = document.getElementById(id);
  if (!active) { previous?.remove(); return; }
  if (previous) return;
  const host = document.createElement('span'); host.id = id; host.setAttribute('aria-hidden', 'true');
  for (const [key,value] of Object.entries({position:'fixed',inset:'0',display:'block','z-index':'2147483647','pointer-events':'none',overflow:'hidden',border:'0',margin:'0',padding:'0',background:'transparent'})) host.style.setProperty(key,value,'important');
  const root = host.attachShadow({mode:'closed'}), glow = document.createElement('div');
  glow.style.cssText = 'position:absolute;inset:0;pointer-events:none;background:radial-gradient(ellipse at 0 0,rgba(129,107,245,.44),transparent 24%),radial-gradient(ellipse at 100% 100%,rgba(91,187,236,.40),transparent 25%),linear-gradient(90deg,rgba(119,140,247,.24),transparent 42px,transparent calc(100% - 42px),rgba(109,185,235,.24)),linear-gradient(0deg,rgba(129,122,241,.28),transparent 45px,transparent calc(100% - 45px),rgba(101,181,234,.25));';
  root.append(glow); document.documentElement.append(host);
  if (motion && !matchMedia('(prefers-reduced-motion: reduce)').matches) glow.animate([{opacity:.5,filter:'hue-rotate(-12deg)'},{opacity:1,filter:'hue-rotate(20deg)'},{opacity:.5,filter:'hue-rotate(-12deg)'}],{duration:4200,iterations:Infinity,easing:'ease-in-out'});
}
