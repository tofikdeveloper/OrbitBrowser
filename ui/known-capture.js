(()=>{try{
 const skip='input,textarea,select,button,[role=textbox],[role=combobox],[contenteditable],script,style,noscript,nav,footer,[hidden],[aria-hidden="true"],[data-private],[data-sensitive]';
 const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);let node,text='',visited=0;
 while((node=walker.nextNode())&&visited++<18000&&text.length<12000){
   const el=node.parentElement;if(!el||el.closest(skip)||!el.getClientRects().length)continue;
   const style=getComputedStyle(el);if(style.visibility!=='visible'||style.display==='none'||style.opacity==='0')continue;
   const value=node.textContent.replace(/\s+/g,' ').trim();if(value)text+=value+'\n';
 }
 return {title:document.title.slice(0,300),text:text.slice(0,12000)};
}catch{return null;}})()
