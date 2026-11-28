/* Orbit's site-specific protection, implemented locally. No entitlement or login changes. */
(settings)=>{
 const supported=/(^|\.)(youtube\.com|youtube-nocookie\.com|youtubekids\.com)$/.test(location.hostname);
 if(!supported)return;
 const enabled=s=>s.blockAds&&!s.exceptions.includes(location.hostname.replace(/^www\./,''));
 if(window.__orbitYouTubeProtection){window.__orbitYouTubeProtection.configure(enabled(settings));return;}
 const nativeParse=JSON.parse,nativeFetch=window.fetch,nativeOpen=XMLHttpRequest.prototype.open,nativeSend=XMLHttpRequest.prototype.send;
 const adKeys=['adPlacements','adSlots','playerAds'];
 let active=false,observer,style,queued=false,lastAd=false;const hooks=[],muted=new Map(),requests=new WeakMap(),rewritten=new WeakSet(),listening=new WeakSet();
 const stats={removed:0,skipped:0,walls:0,revision:'2026-11-28',active:false};
 function prune(value){
  if(!value||typeof value!=='object')return value;
  const clean=o=>{if(!o||typeof o!=='object'||Array.isArray(o))return;for(const key of adKeys)if(Object.prototype.hasOwnProperty.call(o,key)){if(o[key]!=null)stats.removed++;try{delete o[key];}catch{}}
   const notes=o.auxiliaryUi?.messageRenderers;if(notes&&typeof notes==='object'&&notes.enforcementMessageViewModel){try{delete notes.enforcementMessageViewModel;stats.walls++;}catch{}}
   const play=o.playabilityStatus;if(play&&o.streamingData&&play.status!=='OK'&&/enforcement|ad.?block/i.test(JSON.stringify(play.errorScreen||play.reason||''))){play.status='OK';delete play.errorScreen;delete play.reason;stats.walls++;}};
  const player=(o,key)=>{if(!o||typeof o!=='object')return;const v=o[key];if(typeof v==='string'){try{const data=nativeParse(v);clean(data);o[key]=JSON.stringify(data);}catch{}}else clean(v);};
  const shorts=o=>{if(!Array.isArray(o?.entries))return;for(let i=o.entries.length-1;i>=0;i--)if(o.entries[i]?.command?.reelWatchEndpoint?.adClientParams?.isAd===true){o.entries.splice(i,1);stats.removed++;}};
  try{clean(value);player(value,'playerResponse');player(value.endpoint?.watchEndpoint?.unserializedPrefetchData,'playerResponse');shorts(value);shorts(value.reelWatchSequenceResponse);}catch{}return value;
 }
 const parsed=new Proxy(nativeParse,{apply(fn,that,args){const v=Reflect.apply(fn,that,args);return active?prune(v):v;}});
 const targeted=s=>{try{const u=new URL(s,location.href);return /(^|\.)(youtube\.com|youtube-nocookie\.com)$/.test(u.hostname)&&(/\/youtubei\/v\d+\/(player|get_watch|reel_watch_sequence|navigation\/resolve_url)/.test(u.pathname));}catch{return false;}};
 const fetched=new Proxy(nativeFetch,{async apply(fn,that,args){const response=await Reflect.apply(fn,that,args);if(!active||!targeted(args[0]?.url||args[0])||!/(json|text)/i.test(response.headers.get('content-type')||''))return response;
  try{const text=await response.clone().text();if(!active||text.length>4000000)return response;const value=nativeParse(text),before=stats.removed;prune(value);if(before===stats.removed)return response;const headers=new Headers(response.headers);headers.delete('content-length');headers.delete('content-encoding');const clean=new Response(JSON.stringify(value),{status:response.status,statusText:response.statusText,headers});for(const key of ['url','type','redirected'])Object.defineProperty(clean,key,{value:response[key]});return clean;}catch{return response;}
 }});
 const opened=new Proxy(nativeOpen,{apply(fn,that,args){if(rewritten.has(that)){delete that.response;delete that.responseText;rewritten.delete(that);}requests.set(that,targeted(args[1]));return Reflect.apply(fn,that,args);}});
 const sent=new Proxy(nativeSend,{apply(fn,that,args){if(active&&requests.get(that)&&!listening.has(that)){listening.add(that);that.addEventListener('readystatechange',()=>{
  if(!active||!requests.get(that)||that.readyState!==4)return;try{if(that.responseType==='json'){prune(that.response);return;}if(that.responseType!==''&&that.responseType!=='text')return;const text=that.responseText;if(text.length>4000000)return;const value=nativeParse(text),before=stats.removed;prune(value);if(before!==stats.removed){const clean=JSON.stringify(value);Object.defineProperties(that,{response:{configurable:true,get:()=>clean},responseText:{configurable:true,get:()=>clean}});rewritten.add(that);}}catch{}
 },{capture:true});}return Reflect.apply(fn,that,args);}});
 function trap(name){const descriptor=Object.getOwnPropertyDescriptor(window,name);if(descriptor&&!descriptor.configurable){try{prune(window[name]);}catch{}return;}let value;try{value=window[name];}catch{}if(value&&active)prune(value);const get=()=>value,set=v=>{value=active?prune(v):v;};Object.defineProperty(window,name,{configurable:true,enumerable:descriptor?.enumerable??true,get,set});hooks.push(()=>{const now=Object.getOwnPropertyDescriptor(window,name);if(now?.get===get){if(descriptor){if('value'in descriptor)descriptor.value=value;Object.defineProperty(window,name,descriptor);}else{delete window[name];if(value!==undefined)window[name]=value;}}});}
 const selector='ytd-ad-slot-renderer,ytd-display-ad-renderer,ytd-promoted-sparkles-web-renderer,ytd-in-feed-ad-layout-renderer,ytd-banner-promo-renderer,.ytp-ad-overlay-container,ytd-reel-video-renderer[is-ad]';
 function wall(){const views=document.querySelectorAll('ytd-enforcement-message-view-model');if(!views.length)return;for(const view of views){const box=view.closest('tp-yt-paper-dialog,ytd-popup-container > *')||view;box.remove();stats.walls++;}
  for(const back of document.querySelectorAll('tp-yt-iron-overlay-backdrop'))back.remove();document.body?.style.removeProperty('overflow');
  const video=document.querySelector('#movie_player video');if(video&&video.paused&&!video.ended)video.play?.().catch(()=>{});}
 function scan(){queued=false;if(!active)return;wall();for(const el of document.querySelectorAll(selector)){if(!el.hasAttribute('data-orbit-ad-hidden')){el.setAttribute('data-orbit-ad-hidden','');stats.removed++;}}
  const player=document.querySelector('#movie_player');let stitched=false,progress;try{stitched=String(player?.getStatsForNerds?.()?.debug_info||'').startsWith('SSAP, AD');if(stitched)progress=player.getProgressState?.();}catch{}const ad=stitched||Boolean(player?.classList.contains('ad-showing')||player?.classList.contains('ad-interrupting'));if(player)player.toggleAttribute('data-orbit-playing-ad',ad);
  if(!ad){lastAd=false;for(const [v,original]of muted){v.muted=original;}muted.clear();return;}
  const video=player.querySelector('video');if(video&&!muted.has(video)){muted.set(video,video.muted);video.muted=true;}
  if(stitched&&Number.isFinite(progress?.duration)&&progress.duration>0&&progress.duration<180&&typeof player.seekTo==='function'){player.seekTo(progress.duration);if(!lastAd)stats.skipped++;lastAd=true;return;}
  const skip=player.querySelector('.ytp-ad-skip-button-modern,.ytp-ad-skip-button,.ytp-skip-ad-button');if(skip&&skip.getClientRects().length){skip.click();if(!lastAd)stats.skipped++;lastAd=true;}
  else if(video&&Number.isFinite(video.duration)&&video.duration>0&&video.duration<180&&video.currentTime<video.duration-.1){try{video.currentTime=video.duration;if(!lastAd)stats.skipped++;lastAd=true;}catch{}}
 }
 function schedule(){if(!queued){queued=true;queueMicrotask(scan);}}
 function configure(on){if(on===active)return;active=on;stats.active=on;
  if(on){try{if(window.google_ad_status===undefined)window.google_ad_status=1;}catch{}JSON.parse=parsed;window.fetch=fetched;XMLHttpRequest.prototype.open=opened;XMLHttpRequest.prototype.send=sent;trap('ytInitialPlayerResponse');trap('playerResponse');
   style=document.createElement('style');style.textContent='[data-orbit-ad-hidden]{display:none!important}#movie_player.ad-showing video,#movie_player.ad-interrupting video,#movie_player[data-orbit-playing-ad] video{visibility:hidden!important}';
   const boot=()=>{if(!active)return;if(!style.isConnected)document.documentElement.append(style);observer=new MutationObserver(schedule);observer.observe(document.documentElement,{subtree:true,childList:true,attributes:true,attributeFilter:['class','is-ad']});scan();};if(document.documentElement)boot();else document.addEventListener('DOMContentLoaded',boot,{once:true});document.addEventListener('yt-navigate-finish',schedule);document.addEventListener('loadedmetadata',schedule,true);document.addEventListener('timeupdate',schedule,true);
  }else{if(JSON.parse===parsed)JSON.parse=nativeParse;if(window.fetch===fetched)window.fetch=nativeFetch;if(XMLHttpRequest.prototype.open===opened)XMLHttpRequest.prototype.open=nativeOpen;if(XMLHttpRequest.prototype.send===sent)XMLHttpRequest.prototype.send=nativeSend;while(hooks.length)hooks.pop()();observer?.disconnect();style?.remove();document.querySelectorAll('[data-orbit-ad-hidden]').forEach(e=>e.removeAttribute('data-orbit-ad-hidden'));for(const [v,original]of muted)v.muted=original;muted.clear();document.removeEventListener('yt-navigate-finish',schedule);document.removeEventListener('loadedmetadata',schedule,true);document.removeEventListener('timeupdate',schedule,true);document.querySelector('#movie_player')?.removeAttribute('data-orbit-playing-ad');}
 }
 Object.defineProperty(window,'__orbitYouTubeProtection',{value:{configure,snapshot:()=>({...stats})},configurable:true});configure(enabled(settings));
}
