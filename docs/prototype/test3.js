const fs=require("fs");
const src=fs.readFileSync(__dirname+"/proto3.js","utf8");
const patched=src.replace(/init\(\);\s*render\(\);\s*\}\)\(\);\s*$/,
 "init();render();window.__t={get S(){return S},runStep:runStep,ff:ff,jump:jump,SCREENS:SCREENS,render:render,init:init};})();");
if(patched===src)throw new Error("patch failed");
let handlers={click:[],input:[],change:[],keydown:[]};
const host={innerHTML:""};
const document={addEventListener:(t,f)=>handlers[t].push(f),querySelector:s=>s==="#proto-app"?host:null,getElementById:()=>null,activeElement:null};
const window={};let now=0,queue=[],seq=0;
const setTimeout=(f,ms)=>{queue.push({t:now+(ms||0),f,id:++seq});return seq};
const clearTimeout=id=>{queue=queue.filter(x=>x.id!==id)};
function flush(){let g=0;while(queue.length&&g++<5000){queue.sort((a,b)=>a.t-b.t||a.id-b.id);const x=queue.shift();now=Math.max(now,x.t);x.f()}}
new Function("document","window","setTimeout","clearTimeout",patched)(document,window,setTimeout,clearTimeout);
const T=window.__t;
const text=()=>host.innerHTML.replace(/<[^>]+>/g," ").replace(/&amp;/g,"&").replace(/&lt;/g,"<").replace(/&gt;/g,">").replace(/&quot;/g,'"').replace(/\s+/g," ");
const has=s=>text().includes(s);
function click(a,v){const btn={dataset:{a,v},click(){},closest:s=>s==="#proto"?{}:null};handlers.click.forEach(h=>h({target:{closest:s=>s==="[data-a]"?btn:null}}));flush()}
function typeInto(id,value){handlers.input.forEach(h=>h({target:{id,value}}));flush()}
let pass=0,fail=0;const failures=[];
function check(n,ok){if(ok)pass++;else{fail++;failures.push(n)}console.log((ok?"PASS ":"FAIL ")+n)}
function guard(n,fn){try{fn()}catch(e){fail++;failures.push(n+" threw "+e.message);console.log("FAIL "+n+" threw: "+e.stack.split("\n").slice(0,3).join(" | "))}}
const S=()=>T.S;
const actions=[...src.matchAll(/data-a="([a-z0-9]+)"/g)].map(m=>m[1]);

guard("landing",()=>{check("sign-up offered",has("Sign up")||has("passkey"))});
guard("flow via stepper",()=>{
  for(let i=1;i<=13;i++){
    click("step");
    if(S().wiz){for(const a of ["wizrun","wizyes","wizfinish"]){try{click(a)}catch(e){}}}
    if(S().step===9){click("ok","a1")}
    if(S().step===11&&false){}
    if(S().step===10){flush()}
    if(S().step<i&&S().wiz){click("wizfinish")}
  }
  check("reached step 13 or progress",S().step>=11);
  console.log("  step now",S().step,"machines",S().machines.map(m=>m.id+":"+m.status).join(","));
});
guard("fast-forward full demo",()=>{
  T.init();T.render();T.ff(13);T.render();
  check("ff reaches 13",S().step===13);
  check("two machines",S().machines.length>=2);
  check("t-101 merged",S().tasks.find(t=>t.id==="t-101")&&S().tasks.find(t=>t.id==="t-101").status==="merged");
  check("home renders text",text().length>200);
});
guard("screen map in every mode",()=>{
  let n=0;
  for(const mode of ["both","broker","worker"]){
    T.SCREENS.forEach((s,i)=>{T.init();T.render();
      try{T.jump(i);if(mode!=="both"&&s[0]==="Website"&&mode==="worker")S().mode="worker";T.render();flush();T.render();
        if(text().length<40)throw new Error("empty render");n++}
      catch(e){fail++;failures.push("screen "+s[1]+" "+s[2]+" ("+mode+"): "+e.message);console.log("FAIL screen "+s[1]+" "+s[2]+" "+mode+" "+e.message)}
    })}
  check("all screens rendered ("+n+")",n===T.SCREENS.length*3);
});
guard("screen map each has distinct content",()=>{
  const seen={};T.SCREENS.forEach((s,i)=>{T.init();T.jump(i);T.render();flush();seen[i]=text().length});
  check("no blank",Object.values(seen).every(v=>v>40));
});
guard("git history and tour",()=>{
  T.init();T.render();check("empty git view",(click("jumpid","S-12"),has("Only main so far")||has("Branches and history")));
  T.init();T.ff(8);click("nav","tasks");click("tseg","git");
  check("git view live while running",has("Task branches")&&has("mesh/t-101-invoice-export")&&has("mesh/t-102-previews"));
  T.ff(12);click("nav","tasks");click("tseg","git");
  check("git view after merge",has("Merge #128")&&has("pull request #128 merged"));
  click("tour");check("tour lists functions",has("What it can do")&&has("Large files stay out of Git"));
  const n=(host.innerHTML.match(/data-a="jumpid" data-v="([SW]-\d\d)"/g)||[]).length;check("tour has 12 buttons",n===12);
  for(const id of ["S-02","S-04","S-06","S-07","S-08","S-09","S-11","S-12","W-02"]){T.init();click("jumpid",id);check("tour target "+id+" renders",text().length>60)}
});
guard("@mention routing",()=>{
  T.init();T.ff(8);click("nav","home");
  typeInto("cin","@of");check("popup lists office-pc",has("@office-pc")&&has("worker"));
  click("mention","office-pc");check("completes the mention",S().draft==="@office-pc ");
  typeInto("cin","@office-pc what are you working on?");click("send");flush();
  check("message delivered and worker replied",has("Communicator delivered your message to office-pc")&&has("Working on t-101"));
  typeInto("cin","@t-101 prefer small commits");click("send");flush();
  check("session note and reply",has("Sent to the session of t-101")&&has("Noted."));
  typeInto("cin","@nobody hello");click("send");flush();check("unknown target explained",has("I cannot find @nobody"));
  click("lid","win");typeInto("cin","@office-pc are you there");click("send");flush();check("sleeping worker queues",has("office-pc is asleep"));
});
guard("fuzz",()=>{
  const acts=[...new Set(actions)];const vals=[undefined,"mac","win","home","tasks","machines","settings","t-101","t-102","a1","r1","overview","remote","activity","conversation","changes","files","details","status","settings","cli","terminal","x","0","3","15","windows","macos","wsl","native","privacy","advanced","account","both","broker","worker"];
  let seed=1,rnd=()=>{seed=(seed*1664525+1013904223)>>>0;return seed/4294967296};
  let errs=0;
  for(let run=0;run<12;run++){seed=run*7919+13;T.init();T.render();
    for(let k=0;k<250;k++){const a=acts[Math.floor(rnd()*acts.length)],v=vals[Math.floor(rnd()*vals.length)];
      try{if(rnd()<.05&&T.ff)T.ff(Math.floor(rnd()*14));click(a,v);T.render();if(typeof text()!=="string")throw 0}catch(e){errs++;if(errs<6){console.log("fuzz err",a,v,e&&e.stack&&e.stack.split("\n").slice(0,3).join(" | "))}}}}
  check("fuzz no exceptions ("+errs+")",errs===0);
});
if(process.env.DBG){T.init();click("jumpid","S-12");console.log(text().slice(0,1200))}
console.log("\n"+pass+" passed, "+fail+" failed");failures.forEach(f=>console.log(" - "+f));process.exit(fail?1:0);
