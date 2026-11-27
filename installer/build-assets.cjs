// Code-native artwork; the supplied Orbit mark is reused without alteration.
const fs=require('node:fs/promises'),path=require('node:path');
const {chromium}=require('playwright-core');
(async()=>{
 const folder=path.join(__dirname,'assets');await fs.mkdir(folder,{recursive:true});
 const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="240" height="510" viewBox="0 0 240 510"><defs><linearGradient id="night" x2=".8" y2="1"><stop stop-color="#151d35"/><stop offset=".55" stop-color="#192443"/><stop offset="1" stop-color="#29233f"/></linearGradient><radialGradient id="glow"><stop stop-color="#7182ff" stop-opacity=".27"/><stop offset="1" stop-color="#7182ff" stop-opacity="0"/></radialGradient></defs><path fill="url(#night)" d="M0 0h240v510H0z"/><ellipse cx="148" cy="394" rx="230" ry="180" fill="url(#glow)"/><g transform="translate(150 400) rotate(-29)" fill="none" stroke="#b5c5ff"><ellipse rx="166" ry="55" opacity=".17"/><ellipse rx="130" ry="44" opacity=".12"/><ellipse rx="204" ry="68" opacity=".08"/><circle r="71" stroke-opacity=".18" fill="#90a5ff" fill-opacity=".035"/></g><g fill="#dce4ff"><circle cx="193" cy="59" r="1" opacity=".4"/><circle cx="207" cy="204" r="1.2" opacity=".55"/><circle cx="27" cy="247" r="1" opacity=".35"/><circle cx="89" cy="315" r="1" opacity=".4"/><circle cx="208" cy="461" r="1" opacity=".4"/><circle cx="38" cy="438" r="1.4" opacity=".6"/><circle cx="143" cy="280" r=".8" opacity=".4"/></g></svg>`;
 await fs.writeFile(path.join(folder,'sidebar.svg'),svg);
 const mark=(await fs.readFile(path.join(__dirname,'../ui/branding/dark.png'))).toString('base64');
 const artwork=svg.replace('</svg>',`<image x="37" y="42" width="60" height="37" href="data:image/png;base64,${mark}"/></svg>`);
 await fs.writeFile(path.join(folder,'sidebar.svg'),artwork);
 const browser=await chromium.launch({headless:true,executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'});
 try{const page=await browser.newPage({viewport:{width:240,height:510},deviceScaleFactor:2});await page.setContent('<style>html,body{margin:0;overflow:hidden}</style>'+artwork);await page.screenshot({path:path.join(folder,'sidebar.png')});}finally{await browser.close();}
})();
