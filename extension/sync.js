import {collect} from "./collect.mjs";
const store=chrome.storage.session;
const host="org.askpext.linkglass";
const kinds=["devices","usage"];
const get=async kind=>(await store.get(kind))[kind];
async function status(kind,entry,value){
  if((await get(kind))?.token===entry.token)
    await store.set({[kind]:{...entry,status:value}});
}
async function read(kind,id,config){
  const [frame]=await chrome.scripting.executeScript({target:{tabId:id},func:collect,args:[kind,config??null]});
  if(!frame.result)throw Error("Page unavailable");
  return frame.result;
}
// The desktop receiver accepts one transaction at a time, even when both
// alarms fire together after the computer wakes up.
let pending=Promise.resolve();
function send(message){
  const result=pending.then(()=>deliver(message));
  pending=result.catch(()=>{});
  return result;
}
async function deliver(message){
  const accepted=await chrome.runtime.sendNativeMessage(host,message);
  if(!accepted) throw Error(accepted===false?"Check the active gateway and selected values.":"Start Linkglass and retry.");
  return "Synced "+(message.kind==="devices"?message.rows.length+" rows · ":"")+new Date().toLocaleTimeString();
}
async function pair(kind,id){
  if(kind==="stop"){
    await store.clear();
    await chrome.alarms.clearAll();
    return "Stopped. Clear both in Linkglass to remove readings.";
  }
  if(!kinds.includes(kind))return "Unknown source";
  const result=await read(kind,id);
  if(result.error)return result.error;
  const value=await send(result.message);
  const entry={id,config:result.config,token:crypto.randomUUID(),status:value};
  await store.set({[kind]:entry});
  await chrome.alarms.create(kind,{periodInMinutes:2});
  return "Paired. Leave this dedicated tab open.";
}
chrome.runtime.onMessage.addListener(({kind,id},sender,reply)=>{
  pair(kind,id).then(reply,e=>reply(e.message));
  return true;
});
chrome.tabs.onRemoved.addListener(async id=>{
  for(const kind of kinds)if((await get(kind))?.id===id){
    await chrome.alarms.clear(kind);
    await store.remove(kind);
  }
});
const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
chrome.alarms.onAlarm.addListener(async ({name:kind})=>{
  const entry=await get(kind);
  if(!entry)return;
  const {id,config,token}=entry;
  try{
    const before=await read(kind,id,config);
    if(before.error)return status(kind,entry,before.error);
    if((await get(kind))?.token!==token)return;
    // Only reload a paired dashboard after confirming the same view still exists.
    const oldDocument=(await chrome.scripting.executeScript({target:{tabId:id},func:()=>performance.timeOrigin}))[0].documentId;
    await chrome.tabs.reload(id);
    for(let i=0;i<8;i++){
      await wait(1800);
      if((await get(kind))?.token!==token)return;
      if((await chrome.tabs.get(id)).status!=="complete")continue;
      const [frame]=await chrome.scripting.executeScript({target:{tabId:id},func:collect,args:[kind,config]});
      if(frame.documentId===oldDocument || !frame.result?.message)continue;
      await status(kind,entry,await send(frame.result.message));
      return;
    }
    await status(kind,entry,"Check sign-in or reopen the paired dashboard.");
  }catch(e){
    await status(kind,entry,"Paused. Check Linkglass and pair again.");
  }
});
