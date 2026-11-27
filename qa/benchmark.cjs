require('./legacy-env16.cjs');
const { chromium, _electron } = require('playwright-core');
const { spawn, execFile } = require('node:child_process');
const { promisify } = require('node:util');
const path=require('node:path');const fs=require('node:fs/promises');const http=require('node:http');
const run=promisify(execFile),project=path.resolve(__dirname,'..'),root=path.join(project,'work'),results=[];
let child,browser,electronApp,chrome;
const server=http.createServer((req,res)=>{
  res.setHeader('Content-Type','text/html; charset=utf-8');
  res.end(`<!doctype html><title>Orbit benchmark ${req.url}</title><style>body{font:14px Arial;background:#f8fafc;color:#24334d;margin:30px}main{display:grid;grid-template-columns:repeat(4,1fr);gap:12px}article{padding:18px;background:white;border:1px solid #ddd;border-radius:12px}canvas{width:100%;height:80px}</style><h1>Stała strona testowa Orbit</h1><p>400 kart, płótno i statyczna tablica danych. Bez zewnętrznych zasobów.</p><canvas id="chart" width="1200" height="150"></canvas><main>${Array.from({length:400},(_,i)=>`<article><h3>Karta ${i}</h3><p>Ten sam dokument w obu wersjach przeglądarki.</p></article>`).join('')}</main><script>window.fixtureData=new Float64Array(65536);for(let i=0;i<fixtureData.length;i++)fixtureData[i]=Math.sin(i);const c=document.getElementById('chart').getContext('2d');c.strokeStyle='#5f7bd7';c.beginPath();for(let i=0;i<1200;i++)c.lineTo(i,75+Math.sin(i/40)*50);c.stroke();setInterval(()=>document.documentElement.dataset.tick=String(Date.now()),1000);</script>`);
});
async function wait(fn,label,timeout=30000){const end=Date.now()+timeout;while(Date.now()<end){if(await fn())return;await new Promise(r=>setTimeout(r,100));}throw new Error(`Timeout ${label}`);}
const state=()=>chrome.evaluate(()=>window.orbit.action('state'));
const action=(type,value)=>chrome.evaluate(([type,value])=>window.orbit.action(type,value),[type,value]);
async function launch(kind,round){
  const profile=path.join(root,`benchmark-${kind}-${round}-${Date.now()}`);
  const env={...process.env,ORBIT_TEST_DATA:profile};delete env.ORBIT_TEST_SLEEP_SECONDS;
  if(kind==='Rust'){
    const port=9420+round;
    env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=`--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1`;
    child=spawn(process.env.ORBIT_RUST_EXE || path.join(project,'target/release/Orbit.exe'),[],{cwd:root,env,windowsHide:false,stdio:'ignore'});
    await wait(async()=>{try{return(await fetch(`http://127.0.0.1:${port}/json/version`)).ok;}catch{return false;}},'Rust endpoint');
    browser=await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    await wait(()=>browser.contexts()[0].pages().some(p=>p.url().startsWith('https://orbit.shell/')),'Rust UI');
    chrome=browser.contexts()[0].pages().find(p=>p.url().startsWith('https://orbit.shell/'));
  }else{
    electronApp=await _electron.launch({executablePath:process.env.ORBIT_ELECTRON_EXE || path.resolve(project,'../../outputs/v0.2/Orbit-win32-x64/Orbit.exe'),args:[],env});
    await electronApp.firstWindow();browser=electronApp.context().browser();
    await wait(()=>electronApp.context().pages().some(p=>p.url().startsWith('file:')),'Electron UI');
    chrome=electronApp.context().pages().find(p=>p.url().startsWith('file:'));
  }
  await chrome.waitForFunction(()=>window.orbit);
  await wait(async()=>!(await state()).tabs[0].loading,'idle');
}
async function close(){
  if(electronApp){await electronApp.close();electronApp=null;browser=null;}
  else{if(chrome)await chrome.evaluate(()=>{window.orbit.action('close').catch(()=>{});return true;}).catch(()=>{});if(browser)await browser.close().catch(()=>{});browser=null;if(child&&!child.killed)child.kill();child=null;}
  chrome=null;await new Promise(r=>setTimeout(r,1000));
}
function median(values){const sorted=[...values].sort((a,b)=>a-b);return(sorted[Math.floor((sorted.length-1)/2)]+sorted[Math.ceil((sorted.length-1)/2)])/2;}
async function measure(kind,round,scenario){
  await new Promise(r=>setTimeout(r,4000));
  const pid=kind==='Rust'?child.pid:electronApp.process().pid;
  const measurementCode=await fs.readFile(path.join(__dirname,'measure-processes.ps1'),'utf8');
  const {stdout}=await run('pwsh.exe',['-NoProfile','-Command',`& { ${measurementCode}\n } -OrbitRootProcessId ${Number(pid)}`],{windowsHide:true,maxBuffer:2*1024*1024});
  const samples=JSON.parse(stdout),first=samples[0],last=samples.at(-1);
  const item={kind,round,scenario,versions:(await state()).versions,workingSetMiB:median(samples.map(s=>s.WorkingSetBytes))/1048576,privateMiB:median(samples.map(s=>s.PrivateBytes))/1048576,cpuOneCorePercent:Math.max(0,(last.CpuSeconds-first.CpuSeconds)/((last.At-first.At)/1000)*100),processes:median(samples.map(s=>s.Processes)),samples};
  results.push(item);console.log(JSON.stringify({kind,round,scenario,workingSetMiB:item.workingSetMiB.toFixed(1),privateMiB:item.privateMiB.toFixed(1),cpuOneCorePercent:item.cpuOneCorePercent.toFixed(2),processes:item.processes}));
  await fs.writeFile(path.join(root,'benchmark-results.json'),JSON.stringify({method:'Sum of root process and recursive descendants; six samples after four-second settling; MiB=1048576 bytes; working sets include shared pages; private bytes are committed memory; two rounds in opposite order.',results},null,2));
}
(async()=>{try{
  await fs.mkdir(root,{recursive:true});await new Promise(r=>server.listen(0,'127.0.0.1',r));const base=`http://127.0.0.1:${server.address().port}`;
  for(const round of [1,2])for(const kind of round===1?['Electron','Rust']:['Rust','Electron']){
    await launch(kind,round);await measure(kind,round,'newtab');
    await action('navigate',`${base}/page1`);await wait(async()=>{const s=await state();return !s.tabs.find(t=>t.id===s.activeId).loading;},'page1');
    await measure(kind,round,'one-web-page');
    for(let i=2;i<=5;i++){await action('new-tab-url',`${base}/page${i}`);await wait(async()=>{const s=await state();return !s.tabs.find(t=>t.id===s.activeId).loading;},`page${i}`);}
    await measure(kind,round,'five-web-pages');await close();
  }
  console.log('BENCHMARK COMPLETE');
}catch(error){console.error(error);process.exitCode=1;}finally{await close().catch(()=>{});await new Promise(r=>server.close(r));}})();
