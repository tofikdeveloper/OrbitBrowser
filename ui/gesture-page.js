(()=>{
 if(window.OrbitGestureTrail)return;
 let host,canvas,ctx,timer,last;
 const labels={L:'Wstecz',R:'Dalej',D:'Nowa karta',UD:'Odśwież',DR:'Zamknij kartę',UR:'Przywróć kartę'};
 window.OrbitGestureTrail={point(x,y,ox,oy,sequence){
  clearTimeout(timer);
  if(!host){host=document.createElement('div');host.style.cssText='position:fixed;inset:0;z-index:2147483647;pointer-events:none';const shadow=host.attachShadow({mode:'closed'});canvas=document.createElement('canvas');canvas.width=innerWidth;canvas.height=innerHeight;canvas.style.cssText='width:100%;height:100%;display:block';shadow.append(canvas);document.documentElement.append(host);ctx=canvas.getContext('2d');ctx.lineCap='round';ctx.lineJoin='round';last=[ox,oy];}
  ctx.strokeStyle='#91b9ff';ctx.lineWidth=3;ctx.shadowColor='#598ce0';ctx.shadowBlur=9;ctx.beginPath();ctx.moveTo(...last);ctx.lineTo(x,y);ctx.stroke();last=[x,y];
  ctx.clearRect(0,innerHeight-65,innerWidth,65);ctx.shadowBlur=0;ctx.fillStyle='#16191eea';ctx.beginPath();ctx.roundRect(Math.max(8,innerWidth/2-125),innerHeight-58,250,40,12);ctx.fill();ctx.fillStyle='#f5f7fc';ctx.textAlign='center';ctx.font='13px Segoe UI';ctx.fillText((sequence.split('').map(d=>({L:'←',R:'→',U:'↑',D:'↓'}[d])).join(' ')+'   '+(labels[sequence]||'Nieznany gest')),innerWidth/2,innerHeight-33);
  timer=setTimeout(()=>window.OrbitGestureTrail.end(),1800);
 },end(){clearTimeout(timer);host?.remove();host=null;last=null;}};
 if(location.hostname==='translate.google.com'||location.hostname.endsWith('.translate.goog')){
  const fade=()=>document.documentElement?.animate([{opacity:.15},{opacity:1}],{duration:matchMedia('(prefers-reduced-motion:reduce)').matches?0:260,easing:'ease-out'});
  if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',fade,{once:true});else fade();
 }
})();
