const fs=require("fs");
const src=fs.readFileSync(__dirname+"/proto3.js","utf8");
const patched=src.replace(/init\(\);\s*render\(\);\s*\}\)\(\);\s*$/,
 "init();render();window.__t={get S(){return S},runStep:runStep,ff:ff,jump:jump,SCREENS:SCREENS,render:render,init:init};})();");
if(patched===src)throw new Error("patch failed");
let handlers={click:[],input:[],change:[],keydown:[]};
const host={innerHTML:""};
const document={addEventListener:(t,f)=>handlers[t].push(f),querySelector:s=>s==="#proto-app"?host:null,getElementById:()=>null,activeElement:null};
const window={__MAC:true};let now=0,queue=[],seq=0;
const setTimeout=(f,ms)=>{queue.push({t:now+(ms||0),f,id:++seq});return seq};
const clearTimeout=id=>{queue=queue.filter(x=>x.id!==id)};
function flush(){let g=0;while(queue.length&&g++<5000){queue.sort((a,b)=>a.t-b.t||a.id-b.id);const x=queue.shift();now=Math.max(now,x.t);x.f()}}
new Function("document","window","setTimeout","clearTimeout",patched)(document,window,setTimeout,clearTimeout);
const T=window.__t;
const text=()=>host.innerHTML.replace(/<[^>]+>/g," ").replace(/&amp;/g,"&").replace(/&lt;/g,"<").replace(/&gt;/g,">").replace(/&quot;/g,'"').replace(/\s+/g," ");
const has=s=>text().includes(s);
function click(a,v){const btn={dataset:{a,v},click(){},closest:s=>s==="#proto"?{}:null};handlers.click.forEach(h=>h({target:{closest:s=>s==="[data-a]"?btn:null}}));flush()}
let pass=0,fail=0;const failures=[];
function check(n,ok){if(ok)pass++;else{fail++;failures.push(n)}console.log((ok?"PASS ":"FAIL ")+n)}
function guard(n,fn){try{fn()}catch(e){fail++;failures.push(n+" threw "+e.message);console.log("FAIL "+n+" threw: "+e.stack.split("\n").slice(0,3).join(" | "))}}
const S=()=>T.S;
const actions=[...src.matchAll(/data-a="([a-z0-9]+)"/g)].map(m=>m[1]);


guard("natural flow, no demo controls",()=>{
  click("signup");check("wizard open",has("Add a machine")||has("Waiting for your computer"));
  click("wizrun");check("code shown",has("K7QX-MH2P"));
  click("wizyes");flush();
  click("wizfinish");check("machine listed",S().machines.length===1);
  click("ghconnect");click("ghauth");click("connect","claude");click("oauthok");click("connect","codex");click("oauthok");check("continue enabled",S().acc.claude&&S().acc.codex&&S().ghDone);click("setupdone");flush();check("first check ran automatically",S().tasks.some(t=>t.id==="t-100"&&t.status==="done"));
  click("nav","machines");click("addm");check("second wizard",!!S().wiz);
  click("wizrun");click("wizyes");flush();click("wizfinish");check("two machines",S().machines.length===2);
  click("nav","home");click("chip","Fix the Windows export test on Windows machine and render previews of the sample invoices");
  click("send");flush();check("plan appears",!!S().plan);
  click("approve");flush();
  check("approval request arrives by itself",S().inbox.some(i=>i.id==="a1"&&i.state==="open"));
  click("ok","a1");flush();
  check("pull request opens by itself",S().tasks.find(t=>t.id==="t-101").status==="in_review");
  click("merge");check("merged",S().tasks.find(t=>t.id==="t-101").status==="merged");
  click("sleepmac");check("mac asleep",S().machines.find(m=>m.id==="mac").status==="sleeping");
  click("lid","mac");check("mac awake",S().machines.find(m=>m.id==="mac").status==="online");
});
console.log("\n"+pass+" passed, "+fail+" failed");failures.forEach(f=>console.log(" - "+f));process.exit(fail?1:0);
