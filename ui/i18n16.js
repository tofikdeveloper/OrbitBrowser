(()=>{
 'use strict';
 const catalog=window.ORBIT_LOCALES||{},supported=['en','pl','es','ru','de'];let language=supported.includes(document.documentElement.dataset.uiLanguage)?document.documentElement.dataset.uiLanguage:'en',scheduled=false;
 const originals=new WeakMap(),attributes=new WeakMap(),textCache=new Map();
 const sensitive='script,style,svg,code,pre,textarea,input,[translate="no"],[data-user-content],.tab-title,.record-title,.record-subtitle,.start-shortcut:not(.add-shortcut) .start-shortcut-title,.profile-row strong,.extension-open strong,#extension-name,.bookmark-bar-item>span,.bookmark-item>span,.group-page-row>span:last-child,#group-list-title,.tab-group>span:first-child,#tab-preview-title,#tab-preview-url,#devtools-target,#import-source option,.shelf-name,.download-name,#known-context-text';
 const patterns=Object.keys(catalog.en||{}).filter(k=>/\{\d+\}/.test(k)&&k.replace(/\{\d+\}/g,'').replace(/[^\p{L}]/gu,'').length>=3).sort((a,b)=>b.replace(/\{\d+\}/g,'').length-a.replace(/\{\d+\}/g,'').length).map(key=>{const slots=[];let last=0,source='^';for(const m of key.matchAll(/\{(\d+)\}/g)){source+=key.slice(last,m.index).replace(/[.*+?^${}()|[\]\\]/g,'\\$&')+'([\\s\\S]*?)';slots.push(m[1]);last=m.index+m[0].length;}source+=key.slice(last).replace(/[.*+?^${}()|[\]\\]/g,'\\$&')+'$';return{key,slots,regex:new RegExp(source)};});
 function translate(value){if(typeof value!=='string'||!value)return value;const key=value.replace(/\s+/g,' ').trim();if(!key)return value;const cacheKey=language+'\n'+value;if(textCache.has(cacheKey))return textCache.get(cacheKey);const dict=catalog[language]||catalog.en||{};let result=dict[key];if(result===undefined){for(const p of patterns){const match=key.match(p.regex);if(match){const translated=dict[p.key];if(translated){const args={};p.slots.forEach((slot,i)=>args[slot]=match[i+1]);result=translated.replace(/\{(\d+)\}/g,(_,i)=>args[i]??'');break;}}}}if(result===undefined)result=key;const prefix=value.match(/^\s*/)[0],suffix=value.match(/\s*$/)[0];result=prefix+result+suffix;if(textCache.size>1800)textCache.clear();textCache.set(cacheKey,result);return result;}
 let observer;
 function refresh(scope=document){
  observer?.disconnect();
  try{
   const walk=document.createTreeWalker(scope,NodeFilter.SHOW_TEXT);let node;while((node=walk.nextNode())){const el=node.parentElement;if(!el||el.closest(sensitive))continue;const old=originals.get(node),source=old&&node.nodeValue===old.last?old.source:node.nodeValue,target=translate(source);originals.set(node,{source,last:target});if(node.nodeValue!==target)node.nodeValue=target;}
   const nodes=scope.querySelectorAll?.('[title],[aria-label],[placeholder],[alt]')||[];for(const el of nodes){if(el.matches('.tab')||el.closest(sensitive.replace(',textarea,input','')+',.profile-row,.bookmark-bar-item'))continue;let memo=attributes.get(el);if(!memo){memo={};attributes.set(el,memo);}for(const attr of ['title','aria-label','placeholder','alt']){if(!el.hasAttribute(attr))continue;const old=memo[attr],value=el.getAttribute(attr),source=old&&old.last===value?old.source:value,target=translate(source);memo[attr]={source,last:target};if(value!==target)el.setAttribute(attr,target);}}
  }finally{observer?.observe(document.body,{subtree:true,childList:true,characterData:true,attributes:true,attributeFilter:['title','aria-label','placeholder','alt']});}
 }
 function schedule(){if(scheduled)return;scheduled=true;queueMicrotask(()=>{scheduled=false;refresh();});}
 observer=new MutationObserver(schedule);
 window.OrbitI18n=Object.freeze({t:translate,refresh,get language(){return language;},get locale(){return{en:'en-US',pl:'pl-PL',es:'es-ES',ru:'ru-RU',de:'de-DE'}[language];}});
 document.documentElement.lang=language;refresh();
 window.orbit.onState(s=>{const next=s.preferences.uiLanguage;if(supported.includes(next)&&next!==language){language=next;textCache.clear();document.documentElement.lang=language;document.documentElement.dataset.uiLanguage=language;schedule();}});
})();
