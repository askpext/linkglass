import assert from "node:assert/strict";
import {collect} from "./extension/collect.mjs";
const root={nodeType:1,localName:"section",getClientRects:()=>[{}],closest:()=>null,querySelectorAll:()=>[]};
const html={children:[root],innerText:""};
root.parentElement=html;
globalThis.window={getSelection:()=>({rangeCount:1,getRangeAt:()=>({commonAncestorContainer:root})})};
globalThis.document={documentElement:html,querySelector:()=>root,querySelectorAll:()=>[]};
globalThis.location=new URL("https://www.jio.com/dashboard");
root.innerText="Account 1234567890 Used 12.5 GB Remaining 287.5 GB";
const usage=collect("usage");
assert.deepEqual(usage.message.rows,["Used 12.5 GB Remaining 287.5 GB"]);
root.innerText="Used 13 GB Remaining 287 GB";
assert.deepEqual(collect("usage",usage.config).message.rows,["Used 13 GB Remaining 287 GB"]);
root.innerText="Available 300 Mbps";
assert(collect("usage").error);
globalThis.location=new URL("http://192.168.1.1/devices");
assert(collect("usage",usage.config).error);
root.innerText="PC 192.0.2.2 02:00:00:00:00:02\nTV 192.0.2.3";
html.innerText="Connected Devices (3)";
assert(collect("devices").error);
html.innerText="Connected Devices (2)";
const clients=collect("devices");
assert.equal(clients.message.rows.length,2);
html.innerText="Connected Devices (1)";
root.innerText="TV 192.0.2.3";
assert.equal(collect("devices",clients.config).message.rows.length,1);
console.log("Both sources and updates passed");

const events={},session={},received=[];
const hook=name=>({addListener:fn=>events[name]=fn});
globalThis.chrome={
 storage:{session:{async set(data){Object.assign(session,data)},async get(k){return {[k]:session[k]}},async clear(){for(const k in session)delete session[k]}}},
 alarms:{onAlarm:hook("refresh"),async create(){},async clearAll(){}},
 tabs:{onRemoved:hook("close"),async get(){return {status:"complete"}},async reload(){root.innerText="Tablet 192.0.2.4";}},
 runtime:{onMessage:hook("pair"),async sendNativeMessage(_,msg){received.push(msg);return true}},
 scripting:{async executeScript({func,args}){return [{documentId:args?"new":"old",result:func(...(args||[]))}]}}
};
await import("./extension/sync.js");
const pair=kind=>new Promise(resolve=>events.pair({kind,id:2},{},resolve));
assert.match(await pair("devices"),/Paired/);
await events.refresh({name:"devices"});
assert.deepEqual(received.map(v=>v.rows),[["TV 192.0.2.3"],["Tablet 192.0.2.4"]]);
await pair("stop");
await events.refresh({name:"devices"});
assert.equal(received.length,2);
console.log("Pair, refresh and stop passed");
