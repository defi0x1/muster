(function(){
"use strict";
var S,timers=[],clock=0;
var CODE="K7QX-MH2P";
var NAV=[["home","Home"],["machines","Workers"],["settings","Settings"]];
var NAVI={home:'<path d="M3 11l9-8 9 8"/><path d="M5 10v10h14V10"/>',chat:'<path d="M21 15a2 2 0 0 1-2 2H8l-5 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>',tasks:'<path d="M9 6h12M9 12h12M9 18h12"/><path d="M3 6l1 1 2-2M3 12l1 1 2-2M3 18l1 1 2-2"/>',machines:'<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>',settings:'<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1"/>'};
var STEPS=["Sign up","Add your first worker","Connect your repository","Run a first check","Add a second worker (office PC)","Ask for two things","See the plan the agent proposes","Approve the plan and watch it run","A task needs your approval (phone)","Tests fail, the agent fixes them","Review the changes and merge","Close the lid on the first worker","Open the lid and pick up"];
var PROMPT="The invoice export test fails on my office PC. Fix it. Also render PDF previews of the sample invoices on the Mac.";
var CMD={macos:"curl -fsSL https://muster.example/install | sh -s -- --code "+CODE,linux:"curl -fsSL https://muster.example/install | sh -s -- --code "+CODE,
 wsl:"wsl --install   # needs administrator rights and a restart, once\nirm https://muster.example/install.ps1 | iex; muster pair "+CODE,native:"irm https://muster.example/install.ps1 | iex; muster pair "+CODE+" --native"};
var TPL={
 macos:{id:"mac",labels:["macOS","arm64","xcode","docker"],name:"macbook-air",kind:"Mac",where:"Home",os:"macOS 15",sandbox:"Sandboxed",strong:true,slots:2,always:false,conn:"direct",
  agents:[["Claude Code","Installed","uses your Claude account"],["Codex","Installed","uses your Codex account"]]},
 windows:{id:"win",labels:["windows","wsl2","vpn:corp","prod-db"],name:"office-pc",kind:"PC",where:"Office",os:"Windows 11",sandbox:"Sandboxed (WSL2)",strong:true,slots:2,always:false,conn:"relay",
  agents:[["Claude Code","Installed","uses your Claude account"],["Codex","Installed","uses your Codex account"]]},
 linux:{id:"srv",labels:["linux","always-on","gpu"],name:"home-server",kind:"Server",where:"Home",os:"Ubuntu 24.04",sandbox:"Sandboxed",strong:true,slots:3,always:true,conn:"direct",
  agents:[["Claude Code","Installed","uses your Claude account"]]}};
var DIFF=[
 {f:"src/export/invoice.ts",h:"@@ -41,7 +41,7 @@ export function formatRow(row: Row)"},
 {t:"c",n:41,x:"  const total = money(row.total);"},
 {t:"d",n:42,x:"-  const date = new Date(row.date).toLocaleDateString();"},
 {t:"a",n:42,x:"+  const date = formatDate(row.date, { timeZone: \"UTC\" });"},
 {t:"c",n:43,x:"  return [row.id, date, total].join(\",\");"},
 {f:"tests/export/invoice.test.ts",h:"@@ -18,6 +18,14 @@"},
 {t:"c",n:18,x:"  it(\"exports the invoice date\", () => {"},
 {t:"a",n:19,x:"+    // regression: local time moved the date by one day on Windows"},
 {t:"a",n:20,x:"+    process.env.TZ = \"America/Los_Angeles\";"},
 {t:"a",n:21,x:"+    expect(formatRow(sample)).toContain(\"2026-03-01\");"},
 {t:"c",n:22,x:"  });"}];
var ARTS=[
 {p:"previews/invoice-001.png",s:"3.1 MB",h:"9f2c41ab"},{p:"previews/invoice-002.png",s:"3.2 MB",h:"4be07d12"},
 {p:"previews/invoice-003.png",s:"3.0 MB",h:"c81a90e3"},{p:"previews/invoice-004 to 012.png (9 files)",s:"28.6 MB",h:"various"},
 {p:"previews/invoices-bundle.pdf",s:"54 MB",h:"7d3f5c88"}];
var TREE=["AGENTS.md","package.json","src/","  export/","    invoice.ts","  shared/","tests/","  export/","    invoice.test.ts"];
var ICON={
 need:'<svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><path d="M6 .8 11.2 6 6 11.2.8 6Z" fill="currentColor"/><rect x="5.4" y="3" width="1.2" height="3.6" fill="#fff"/><rect x="5.4" y="7.6" width="1.2" height="1.2" fill="#fff"/></svg>',
 failed:'<svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><rect x="1" y="1" width="10" height="10" rx="1.5" fill="currentColor"/><path d="M4 4l4 4M8 4l-4 4" stroke="#fff" stroke-width="1.3" fill="none"/></svg>',
 working:'<svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><circle cx="6" cy="6" r="4.2" fill="none" stroke="currentColor" stroke-width="1.7" stroke-dasharray="14 12"><animateTransform attributeName="transform" type="rotate" from="0 6 6" to="360 6 6" dur="1.2s" repeatCount="indefinite"/></circle></svg>',
 ready:'<svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><circle cx="6" cy="6" r="5" fill="currentColor"/><path d="M3.6 6.2l1.7 1.7 3.2-3.4" stroke="#fff" fill="none" stroke-width="1.3"/></svg>',
 asleep:'<svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><path d="M8.5 7.8A4 4 0 0 1 4.2 3.5 4 4 0 1 0 8.5 7.8Z" fill="currentColor"/></svg>',
 offline:'<svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><circle cx="6" cy="6" r="4.3" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M3 9l6-6" stroke="currentColor" stroke-width="1.4"/></svg>'};

function $(s,r){return (r||document).querySelector(s)}
function esc(s){return String(s).replace(/[&<>"]/g,function(c){return {"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;"}[c]})}
var SITE={id:"site",name:"built-in worker",kind:"Built-in",where:"Next to this website",os:"Linux container",status:"online",always:true,conn:"direct",slots:0,labels:["linux","always-on","built-in"],agents:[["Claude Code","Installed","uses your Claude account"],["Codex","Installed","uses your Codex account"]],sandbox:"Sandboxed",strong:true,seen:"now",termAllowed:false};
function M(id){if(id==="site")return SITE;return S.machines.filter(function(m){return m.id===id})[0]}
function T(id){return S.tasks.filter(function(t){return t.id===id})[0]}
function pad(n){return (n<10?"0":"")+n}
function stamp(){clock+=11;return pad(Math.floor(clock/60))+":"+pad(clock%60)}
function ev(t,k,x){t.events.push({t:stamp(),k:k,x:x})}
function later(ms,fn){if(S.instant){fn();return}timers.push(setTimeout(function(){fn();render()},ms))}
function addAud(x){S.aud.unshift(x)}
function toast(x){S.toast=x;render();timers.push(setTimeout(function(){S.toast="";render()},2600))}
function altHost(){var c=S.machines.filter(function(m){return m.status==="online"&&m.id!==S.host});var a=c.filter(function(m){return m.always})[0];return a||c[0]||null}
function nid(m){return "w:"+m}
function ek(a,b){return a<b?a+"|"+b:b+"|"+a}
function st(kind,label){return '<span class="st '+kind+'">'+ICON[kind]+'<span>'+esc(label)+'</span></span>'}
function wire(a,b,kind,text){
  S.wire.unshift({t:stamp(),a:a,b:b,kind:kind,x:text});S.wire=S.wire.slice(0,80);
  var k=ek(a,b);S.lit[k]=(S.lit[k]||0)+1;later(1500,function(){S.lit[k]=Math.max(0,(S.lit[k]||1)-1)});
}
function nname(n){if(n==="browser")return"your browser";if(n==="phone")return"your phone";if(n==="broker")return"the website";if(n==="git")return"GitHub";if(n==="bucket")return"your storage";var m=M(n.slice(2));return m?m.name:n}
function run(m){return S.tasks.filter(function(t){return t.mid===m.id&&(t.status==="working"||t.status==="needs_input")&&!t.paused&&!t.stopped}).length}
function load(m){var r=m.status==="sleeping"?0:run(m);return {cpu:m.status==="sleeping"?0:Math.min(95,9+r*34),mem:m.status==="sleeping"?0:Math.min(90,26+r*24)}}
function tstate(t){
  var m=M(t.mid),asleep=m&&m.status==="sleeping";
  if(t.stopped)return ["offline","Stopped"];
  if(t.status==="failed")return ["failed","Failed"];
  if(t.paused)return ["asleep","Paused"];
  if(asleep&&(t.status==="working"||t.status==="needs_input"))return ["asleep","Asleep, will resume"];
  if(t.status==="needs_input")return ["need","Needs you"];
  if(t.status==="in_review")return ["ready","Ready to review"];
  if(t.status==="merged"||t.status==="done")return ["ready","Done"];
  if(t.status==="queued")return ["working","Waiting for a free worker"];
  return ["working","Working"];
}
function tpill(t){var s=tstate(t);return st(s[0],s[1])}
function mstate(m){
  if(m.status==="sleeping")return ["asleep","Asleep"];
  if(m.status==="offline")return ["offline","Offline"];
  return run(m)?["working","Working"]:["ready","Online"];
}
function mpill(m){var s=mstate(m);return st(s[0],s[1])}
function connText(m){return m.conn==="direct"?"Connected directly":"Connected via the website (slower)"}

function init(){
  timers.forEach(clearTimeout);timers=[];clock=0;
  S={mode:"both",stage:"landing",repoPhase:0,view:"home",step:0,host:null,wm:null,wtab:"status",tsel:null,ttab:"conversation",tfiles:false,tgit:false,msel:null,mtab:"overview",rsub:"terminal",stab:"connections",
    typing:false,plan:null,approved:false,phone:false,modal:null,toast:"",wiz:null,pend:null,instant:false,term:{},tlog:{},cmt:null,draft:"",old:null,wf:"all",steer:"",repoOn:false,account:false,
    machines:[],msgs:[],tasks:[],inbox:[],aud:[],decisions:[],wire:[],hub:[],lit:{},notif:{push:true,digest:false,offline:true},acc:{claude:null,codex:null},ghDone:false,pol:{peer:"open",ro:true,tests:true,db:false,approve:true,pk:true,second:false},store:{keep:"90"},audf:"all"};
}
function mkTasks(){return [
 {id:"t-101",title:"Fix the invoice export test on Windows",mid:"win",needs:["windows"],agent:"Claude Code",why:"Needs Windows, where the test fails.",branch:"muster/t-101-invoice-export",pr:"",status:"queued",
  owned:["src/export/**","tests/export/**"],ro:["src/shared/**"],accept:"npm test -- export",budget:"150k tokens · 20 min · 2 review rounds",cost:0,ver:null,events:[],arts:[],pushed:false,
  goal:"The invoice export test fails on Windows. Find the cause and fix it without changing the export format."},
 {id:"t-102",title:"Render PDF previews of the sample invoices",mid:"mac",needs:["macOS"],agent:"Codex",why:"The sample files and the preview renderer are on macbook-air.",branch:"muster/t-102-previews",pr:"",status:"queued",
  owned:["tools/preview/**"],ro:["docs/samples/**"],accept:"muster verify previews --count 12",budget:"60k tokens · 10 min · 1 review round",cost:0,ver:null,events:[],arts:[],pushed:false,
  goal:"Render each sample invoice to PDF and PNG and attach the results as artifacts."}]}

/* ---------- live scenario: a seeded mesh at work ---------- */
var LIVE=[
 {id:"t-201",sctx:"Use the existing csv helpers in src/shared. Keep the import under 200 lines.",role:"coding",short:"CSV import",title:"Add CSV import to the invoice page",mid:"mac",agent:"Claude Code",branch:"muster/t-201-csv-import",steps:[
  ["Read AGENTS.md and src/invoices/"],["Wrote src/invoices/csv.ts (parser)"],["Added tests/invoices/csv.test.ts"],["Ran npm test -- invoices: 2 failed"],["Fixed header detection for quoted commas"],["Ran npm test -- invoices: 31 passed"],["Pushed the branch and opened pull request #58",["worker-1","Communicator","Done: tests pass (31). Pull request #58 is open"]]]},
 {id:"t-202",role:"reviewing",short:"review of #58",title:"Review pull request #58 (CSV import)",mid:"win",agent:"Codex",branch:"muster/t-202-review-58",steps:[
  ["Fetched muster/t-201-csv-import"],["Read the diff: 3 files, +212 -8"],["Ran npm test on Windows: 31 passed"],["Found a problem: a file with a byte order mark is not read (csv.ts line 40)",["worker-2","worker-1","Review note on #58: handle a byte order mark in csv.ts line 40"]],["Waited for worker-1 to fix it"],["Checked the fix: no more findings",["worker-2","Communicator","Review of #58 done: one fix requested, now resolved"]]]},
 {id:"t-203",role:"planning",short:"multi-currency",title:"Plan multi-currency support",mid:"srv",agent:"Claude Code",branch:"muster/t-203-plan-currency",steps:[
  ["Listed every place that formats a price (14 files)"],["Drafted the data change: add a currency to each invoice"],["Split the work into 3 tasks that touch different files"],["Estimated effort and risk for each task"],["Wrote docs/plans/multi-currency.md"],["Sent the plan to the communicator for your approval",["worker-3","Communicator","Plan ready: 3 tasks, 2 days. See docs/plans/multi-currency.md"]]]},
 {id:"t-204",role:"testing",short:"full test run",title:"Run the full test suite on macOS and Linux",mid:"mini",agent:"Codex",branch:"muster/t-204-full-tests",steps:[
  ["Pulled the postgres:16-alpine test image"],["Started the test database"],["Ran unit tests: 412 passed"],["Ran integration tests: 118 passed"],["Ran the browser tests: 2 failed, retrying"],["Browser tests: 36 passed"],["Wrote the report to tests/report.md",["worker-4","Communicator","Full suite green on macOS and Linux: 566 tests"]]]}
];
var PEER=[["win","mac","Review of #58: csv.ts line 40 does not handle a byte order mark."],["mac","win","Thanks. Only line 40, or the other readers too?"],["win","mac","Only the import reader. The export reader is fine."],["mac","win","Fixed in 9f3c2a1. Can you run it again on Windows?"],["win","mac","Re-ran on Windows: 31 passed. No more findings."],["srv","mini","For the plan: how long does the full suite take?"],["mini","srv","About 6 minutes on macOS and 9 on Linux."]];
function seedLive(){
  init();
  var mk=function(id,name,tp,over){var t=TPL[tp];return Object.assign({agentLogin:"broker",scope:"computer",id:id,name:name,kind:t.kind,where:t.where,os:t.os,status:"online",sandbox:t.sandbox,strong:t.strong,slots:3,seen:"now",always:t.always,conn:t.conn,agents:[["Claude Code","Installed","uses your Claude account"],["Codex","Installed","uses your Codex account"]],labels:t.labels,termAllowed:false,awake:true,login:true,accept:true},over||{})};
  S.account=true;S.stage="app";S.view="home";S.step=10;S.live=true;S.repoOn=true;S.ghDone=true;S.host="site";S.wm="mac";S.mode="both";
  S.acc={claude:{email:"you@example.com",plan:"Max",when:"3 days ago"},codex:{email:"you@example.com",plan:"Plus",when:"3 days ago"}};
  S.machines=[mk("mac","worker-1","macos"),mk("win","worker-2","windows"),mk("srv","worker-3","linux",{labels:["linux","always-on","gpu"]}),mk("mini","worker-4","macos",{os:"macOS 15 (Mac mini)",where:"Office",always:true,labels:["macOS","arm64","docker","always-on"]})];
  var CTX={mac:["coder","Writes features and fixes in src/. Small commits, tests first. Never touches docs/plans."],win:["reviewer","Reviews pull requests from the other workers. Read-only on main. Runs the tests on Windows before it says ok."],srv:["planner","Plans work and writes docs/plans/. Does not change source files."],mini:["tester","Runs the full test suite on macOS and Linux and reports. Does not change source files."]};
  S.machines.forEach(function(m){if(CTX[m.id])m.context={role:CTX[m.id][0],text:CTX[m.id][1],file:(m.id==="mac"||m.id==="mini")?".muster/context.md":""}});
  S.tasks=[{id:"t-200",title:"Bump Node to 22 and fix the build",mid:"mac",needs:["macOS"],agent:"Claude Code",why:"Done yesterday.",branch:"muster/t-200-node-22",pr:"#57",status:"merged",owned:["package.json","Dockerfile"],ro:[],accept:"npm test",budget:"60k tokens",cost:0.41,ver:{ok:true,x:"31 passed"},events:[],arts:[],pushed:true,goal:"Move the project to Node 22."}];
  S.tasks[0].events.push({t:"00:10",k:"s",x:"Pull request #57 merged"});
  LIVE.forEach(function(d,i){var t={id:d.id,title:d.title,mid:d.mid,needs:[],agent:d.agent,why:"Chosen by the communicator: "+d.role+".",branch:d.branch,pr:"",status:"working",role:d.role,short:d.short,owned:["src/**"],ro:[],accept:"npm test",budget:"150k tokens · 20 min",cost:0,ver:null,events:[],arts:[],pushed:false,pct:14+i*9,idx:0,sctx:d.sctx||"",goal:d.title+"."};
    ev(t,"s","Started on "+M(d.mid).name);ev(t,"c",d.steps[0][0]);S.tasks.push(t)});
  var t4=T("t-204");t4.status="needs_input";t4.idx=0;ev(t4,"s","Waiting for your approval");ev(t4,"c","Wants to run: docker pull postgres:16-alpine");
  S.inbox=[{id:"a2",tid:"t-204",kind:"approval",title:"Approve: pull a test database image",detail:"worker-4 · t-204 · Run the full test suite",cmd:"docker pull postgres:16-alpine",state:"open"}];
  S.msgs=[{k:"user",x:"Add CSV import to the invoice page, get it reviewed, run the full tests, and plan multi-currency."},{k:"agent",x:"Four tasks, each on a different worker: worker-1 writes the import, worker-2 reviews it, worker-4 runs the full tests, and worker-3 plans multi-currency."},{k:"ref",tid:"t-201"},{k:"ref",tid:"t-202"},{k:"ref",tid:"t-203"},{k:"ref",tid:"t-204"}];
  S.hub=[{tid:"t-201",from:"Communicator",to:"worker-1",x:"Start t-201: add CSV import. Only change src/invoices/**"},{tid:"t-202",from:"Communicator",to:"worker-2",x:"Start t-202: review #58 when worker-1 opens it"},{tid:"t-203",from:"Communicator",to:"worker-3",x:"Start t-203: plan multi-currency. Write only docs/plans/**"},{tid:"t-204",from:"Communicator",to:"worker-4",x:"Start t-204: run the full suite on macOS and Linux"},{tid:"t-204",from:"worker-4",to:"Communicator",x:"Needs approval: docker pull postgres:16-alpine"},{tid:"t-204",from:"Communicator",to:"You",x:"Asked you to approve the image"}];
  S.peerlog=[{a:"win",b:"mac",x:"Starting my review of #58 when you open it."}];S.aud=[];addAud("Approval requested: docker pull postgres:16-alpine (worker-4)");addAud("Leased a GitHub token to worker-1 for 15 min");
  var k=0,pk=0;
  (function tick(){
    timers.push(setTimeout(function(){
      if(!S||!S.live)return;
      var d=LIVE[k%LIVE.length];k++;var t=T(d.id);
      if(t&&t.status==="working"&&!t.paused&&!t.stopped){
        t.idx=(t.idx+1)%d.steps.length;var s=d.steps[t.idx];ev(t,"c",s[0]);
        t.pct=Math.min(94,Math.round(14+(t.idx/(d.steps.length-1))*80));
        wire(nid(t.mid),"broker","relay","task update: "+s[0]);
        if(t.idx===d.steps.length-1){t.pr=t.pr||"";if(d.id==="t-201")t.pr="#58"}
        if(s[1]){S.hub.push({tid:t.id,from:s[1][0],to:s[1][1],x:s[1][2]});wire("broker",nid("site"),"relay","passed to the communicator");wire("broker",s[1][1]==="Communicator"?nid("site"):nid(S.machines.filter(function(m){return m.name===s[1][1]})[0]&&S.machines.filter(function(m){return m.name===s[1][1]})[0].id||"mac"),"relay","message")}
      }
      if(k%2===0){var pp=PEER[pk%PEER.length];pk++;S.peerlog.push({a:pp[0],b:pp[1],x:pp[2]});S.peerlog=S.peerlog.slice(-24);wire(nid(pp[0]),nid(pp[1]),"peer",pp[2]);S.hub.push({tid:"",from:M(pp[0]).name,to:M(pp[1]).name,x:pp[2]})}
      render();tick();
    },2300));
  })();
}

/* ---------- setup: account, workers, repository ---------- */
function signup(){
  if(S.account)return;S.account=true;S.stage="app";S.view="machines";S.mode="both";S.step=Math.max(S.step,1);S.modal=null;
  wire("browser","broker","meta","Signed in with GitHub. Muster read your profile and the list of repositories you can pick.");addAud("Signed in with GitHub");
  openWizard("macos");
}
function wizLines(tp,mode){
  var ag=tp.agents.map(function(a){return a[0]+" installed"}).join(" · ")+" (borrows your connected accounts)";
  var l=["$ "+(mode==="windows"?"":"")+"(command copied from the website)","Downloading muster-worker 0.4.2 for "+tp.os+" ...","Signature verified (publisher key pinned)","Connection code: "+CODE+". Check that it matches the website.",
   "Created a key pair on this worker. The private key never leaves it.","This worker is now trusted. It reconnects by itself and renews its own access every 24 hours.",
   "Setup check: git ok · "+ag+" · "+(tp.strong?"sandbox ready":"NO SANDBOX: agents will run unconfined"),"Connected. This worker is ready."];
  return l;
}
function openWizard(os){
  var tp=TPL[os];if(!tp||M(tp.id))return false;
  S.wiz={os:os,tp:Object.assign({},tp),wmode:"wsl",phase:"waiting",scope:"computer",login:"broker",run:false,fail:null,startTrusted:false};
  S.pend={tp:S.wiz.tp,lines:[]};S.view="machines";S.msel=null;S.wm=tp.id;return true;
}
function wizCmd(w){if(w.scope==="folder")return "cd ~/projects/my-app\nmuster worker --code "+CODE+"   # this tab becomes the worker for this folder";return w.os==="windows"?CMD[w.wmode]:CMD[w.os]}
function setWinMode(m){
  var w=S.wiz;if(!w||w.os!=="windows"||w.phase!=="waiting")return;w.wmode=m;
  w.tp.strong=(m==="wsl");w.tp.sandbox=(m==="wsl")?"Sandboxed (WSL2)":"Unconfined (no sandbox)";w.tp.os=(m==="wsl")?"Windows 11 + WSL2":"Windows 11";
  S.pend.tp=w.tp;
}
function wizRun(){
  var w=S.wiz;if(!w||w.phase!=="waiting")return;w.phase="installing";S.pend.lines=[];var lines=wizLines(w.tp,w.os);lines[0]="$ "+CMD[w.os==="windows"?w.wmode:w.os].split("\n").slice(-1)[0];
  (function reveal(i){
    if(!S.wiz||S.wiz!==w||w.phase!=="installing")return;
    S.pend.lines.push(lines[i]);
    if(i===3){wire(nid(w.tp.id),"broker","meta","enroll: connection code and public key");w.phase="confirm";return}
    later(650,function(){reveal(i+1)});
  })(0);
}
function wizConfirm(){
  var w=S.wiz;if(!w||w.phase!=="confirm")return;w.phase="checks";var lines=wizLines(w.tp,w.os);
  (function reveal(i){
    if(!S.wiz||S.wiz!==w||w.phase!=="checks")return;
    S.pend.lines.push(lines[i]);
    if(i===5)wire("broker",nid(w.tp.id),"meta","worker trusted: access valid 24 h, renews by itself");
    if(i===7){
      wire(nid(w.tp.id),"broker","meta","hello: "+w.tp.os+", "+w.tp.slots+" tasks at once");
      var m={agentLogin:w.login||"broker",scope:w.scope||"computer",id:w.tp.id,name:w.tp.name,kind:w.tp.kind,where:w.tp.where,os:w.tp.os,status:"online",sandbox:w.tp.sandbox,strong:w.tp.strong,slots:w.tp.slots,seen:"now",always:w.tp.always,conn:w.tp.conn,agents:w.tp.agents,labels:w.tp.labels,termAllowed:false,awake:true,login:true,accept:true};
      S.machines.push(m);addAud("Worker paired: "+m.name);
      if(!S.host){S.host=m.id;S.msgs=[{k:"event",x:"The communicator runs on "+m.name+". Tools: list workers, start a task, read status."},{k:"agent",x:"Hi. I run on "+m.name+". Tell me what you want done and I will hand it to one of your workers."}]}
      w.phase="done";return}
    later(650,function(){reveal(i+1)});
  })(4);
}
function wizFail(kind){var w=S.wiz;if(!w||w.phase!=="waiting")return;w.phase=kind;S.pend.lines=["$ (command copied from the website)",kind==="firewall"?"Cannot reach muster.example on port 443 (connection timed out)":"Connection code "+CODE+" has expired."]}
function wizRetry(){var w=S.wiz;if(!w||(w.phase!=="firewall"&&w.phase!=="expired"))return;w.phase="waiting";S.pend.lines=[]}
function finishWizard(){
  var w=S.wiz;if(!w||w.phase!=="done")return;var id=w.tp.id;S.wiz=null;S.pend=null;S.wm=id;S.msel=null;
  var n=S.machines.length;
  if(n===1){S.step=Math.max(S.step,2);S.view="home";if(!S.repoOn){S.stage="repo";S.repoPhase=0}}
  else{if(S.step>=4)S.step=Math.max(S.step,5);S.view="machines"}
}
function wizAll(){
  var w=S.wiz;if(!w)return;
  if(w.phase==="waiting")wizRun();
  if(w.phase==="confirm")wizConfirm();
  if(w.phase==="done")finishWizard();
}
function authorizeRepo(){
  if(S.repoOn&&S.stage==="app")return;if(!S.acc.claude)connectAcc("claude");if(!S.acc.codex)connectAcc("codex");S.ghDone=true;S.repoOn=true;S.stage="app";S.view="home";S.step=Math.max(S.step,3);if(window.__MAC&&!S.instant)later(800,function(){firstCheck()});
  wire("broker","git","meta","GitHub App installed on acme/shop-app only. Each task gets its own short-lived token.");addAud("Repository connected: acme/shop-app");
}
function firstCheck(){
  var h=M(S.host);if(!h||!S.repoOn||T("t-100"))return;S.view="home";
  var t={id:"t-100",title:"Check that "+h.name+" can run your repository",mid:h.id,agent:"Claude Code",why:"",branch:"muster/t-100-check",pr:"",status:"working",owned:[],ro:["(whole repository, read only)"],accept:"npm test",budget:"20k tokens · 5 min",cost:0,ver:null,events:[],arts:[],pushed:false,goal:"Make sure this worker can check out the repository and run its tests."};
  S.tasks.push(t);ev(t,"s","Started on "+h.name);S.msgs.push({k:"agent",x:"Let's check that "+h.name+" can run your repository before we give it real work."});S.msgs.push({k:"ref",tid:"t-100"});
  wire("broker",nid(h.id),"meta","task.assign t-100 · short-lived Git token");
  later(1500,function(){ev(t,"c","Ran npm ci and npm test: 24 passed");t.ver={ok:true,x:"24 passed"};t.status="done";t.cost=0.06;ev(t,"s","Done");
    S.msgs.push({k:"agent",x:h.name+" can run acme/shop-app: 24 tests passed. Now tell me what you want done."})});
  S.step=Math.max(S.step,4);
}

/* ---------- demo steps ---------- */
function nav(v){if(v==="chat")v="home";var keep=(v==="tasks");if(keep)v="home";if(["home","machines","settings"].indexOf(v)<0)return;S.view=v;if(!keep){S.tsel=null;S.tfiles=false;S.tgit=false}if(v!=="machines")S.msel=null}
function needStep(n,msg){if(S.step<n){toast(msg||"Run the previous step first");return false}return true}
function runStep(){
  var n=S.step+1;
  if(n>13){toast("The demo is complete. Reset to run it again.");return}
  if(n===1){signup();return}
  if(n===2){if(!needStep(1,"Sign up first"))return;if(S.wiz){wizAll();return}if(!M("mac"))openWizard("macos");if(S.wiz)S.mode="both";if(S.instant)wizAll();return}
  if(n===3){if(!needStep(2,"Add your first worker first"))return;
    if(S.stage!=="repo"){S.stage="repo";S.repoPhase=0}S.repoPhase=1;
    if(S.instant)authorizeRepo();else later(900,function(){authorizeRepo()});return}
  if(n===4){if(!needStep(3,"Connect your repository first"))return;firstCheck();return}
  if(n===5){if(!needStep(4,"Run the first check first"))return;if(M("win")){S.step=5;return}
    if(!S.wiz)openWizard("windows");S.mode="both";if(S.wiz&&S.instant)wizAll();else if(S.wiz)wizAll();return}
  if(n===6){if(!needStep(5)||!M("win")||!M("mac")){toast("The demo needs macbook-air and office-pc");return}nav("home");S.mode="broker";S.msgs.push({k:"user",x:PROMPT});wire("browser","broker","relay","chat message (passes through, not stored)");S.step=6;return}
  if(n===7){if(!needStep(6))return;nav("home");S.step=7;S.typing=true;
    later(1100,function(){S.typing=false;S.plan=mkTasks();
      S.msgs.push({k:"agent",x:"I can split this into two tasks that do not touch the same files, so they can run at the same time. The Windows failure needs office-pc. The previews need the sample files on macbook-air."});
      S.msgs.push({k:"plan"})});return}
  if(n===8){if(!S.plan){toast("Run the previous step first");return}approvePlan();return}
  if(n===9){if(!S.approved){toast("Approve the plan first");return}step9();return}
  if(n===10){if(S.step<9){toast("Run the previous step first");return}
    if(S.inbox.filter(function(i){return i.id==="a1"&&i.state==="open"}).length){toast("Approve or deny the request first, here or on the phone");return}
    step10();return}
  if(n===11){if(S.step<10){toast("Run the previous step first");return}nav("tasks");S.tsel="t-101";S.ttab="changes";S.step=11;return}
  if(n===12){if(S.step<11){toast("Run the previous step first");return}var m=M("mac");if(!m){toast("macbook-air is not paired");return}m.status="sleeping";m.seen="just now";wire(nid("mac"),"broker","meta","connection closed (lid closed)");nav("home");S.step=12;toast("macbook-air went to sleep");return}
  if(n===13){if(S.step<12){toast("Run the previous step first");return}var m2=M("mac");if(!m2){toast("macbook-air is not paired");return}m2.status="online";m2.seen="now";nav("home");
    wire(nid("mac"),"broker","meta","hello (resume): anything queued while asleep is replayed");
    S.msgs.push({k:"event",x:"macbook-air woke up"});
    S.msgs.push({k:"agent",x:(S.host==="mac"?"I am back. History is readable again and nothing was lost. ":"Earlier history on macbook-air is readable again. ")+"While the worker slept, t-101 stayed merged and pull request #128 stayed on GitHub."});
    S.step=13;return}
}
function approvePlan(){
  if(S.approved||!S.plan||!M("win")||!M("mac"))return;S.approved=true;S.tasks=S.tasks.concat(S.plan);S.step=Math.max(S.step,8);
  S.plan.forEach(function(t){S.hub.push({tid:t.id,from:"Communicator",to:M(t.mid).name,x:"Start "+t.id+": "+t.title+". Only change "+t.owned.join(", ")});t.status="working";ev(t,"s","Started on "+M(t.mid).name);wire("broker",nid(t.mid),"meta","task.assign "+t.id+" · short-lived Git token");wire("broker",nid(t.mid),"meta","vault lease: "+lease(t).split(" (")[0]+" session for "+t.id+", expires in 15 min")});
  if(window.__MAC&&!S.instant)later(6800,function(){if(S.step<9&&S.approved)step9()});
  S.msgs.push({k:"event",x:"Communicator started two tasks: t-101 on office-pc, t-102 on macbook-air"});
  S.msgs.push({k:"ref",tid:"t-101"});S.msgs.push({k:"ref",tid:"t-102"});
  var a=T("t-101"),b=T("t-102");
  ev(a,"c","Read tests/export/invoice.test.ts and src/export/invoice.ts");wire(nid("win"),"broker","relay","task conversation (passes through, not stored)");
  later(1200,function(){ev(b,"c","Rendered 4 of 12 sample invoices")});
  later(2200,function(){S.msgs.push({k:"event",x:"office-pc asked the communicator: should exported dates use UTC or local time?"});ev(a,"c","Asked the chat agent: UTC or local time?");
    S.hub.push({tid:"t-101",from:"office-pc",to:"Communicator",x:"Should exported dates use UTC or local time?"});wire(nid("win"),"broker","relay","question for the chat agent");wire("broker",nid(S.host),"relay","question passed to the chat agent")});
  later(3400,function(){S.msgs.push({k:"agent",x:"AGENTS.md says exports use UTC, so I answered for you and logged the decision."});
    S.decisions.push("Exported dates use UTC. Answered by the communicator from AGENTS.md (t-101).");ev(a,"c","Answer received: use UTC");
    S.hub.push({tid:"t-101",from:"Communicator",to:"office-pc",x:"Use UTC. Source: AGENTS.md. Decision logged."});wire(nid(S.host),"broker","relay","answer");wire("broker",nid("win"),"relay","answer passed to office-pc")});
  later(4800,function(){ev(b,"c","Rendered 12 of 12 sample invoices");b.ver={ok:true,x:"12 of 12 files, none empty"};b.status="done";b.arts=ARTS;b.cost=0.47;
    ev(b,"s","Files saved");wire(nid("mac"),"bucket","direct","upload 13 files (92 MB), resumable. Skips the website.");wire(nid("mac"),"broker","meta","files saved · fingerprint 7d3f5c88");
    S.msgs.push({k:"agent",x:"t-102 is done. 13 files are saved under the task."})});
}
function step9(){
  var a=T("t-101");a.status="needs_input";ev(a,"s","Waiting for your approval");ev(a,"c","Wants to run: npm install --save-dev tz-mock@2.1.0");
  S.inbox.unshift({id:"a1",kind:"approval",title:"Approve: add a development dependency",detail:"office-pc · t-101 · Fix the invoice export test on Windows",cmd:"npm install --save-dev tz-mock@2.1.0",state:"open"});
  S.hub.push({tid:"t-101",from:"office-pc",to:"Communicator",x:"Needs approval: npm install --save-dev tz-mock@2.1.0"});S.hub.push({tid:"t-101",from:"Communicator",to:"You",x:"Asked you to approve the dependency"});wire(nid("win"),"broker","meta","permission request: npm install --save-dev tz-mock");wire("broker","phone","meta","push notification: needs your approval");
  toast('Push notification sent to your phone');S.step=9;
}
function step10(){
  var a=T("t-101");S.step=10;
  ev(a,"c","Ran npm test -- export: 1 failed, 23 passed (expected 2026-03-01, got 2026-02-28)");a.ver={ok:false,x:"1 failed, 23 passed"};
  later(1300,function(){ev(a,"c","Patched src/export/invoice.ts to format dates in UTC and added a regression test")});
  later(2600,function(){ev(a,"c","Ran npm test -- export: 24 passed");a.ver={ok:true,x:"24 passed"}});
  later(3600,function(){a.status="in_review";a.pr="#128";a.cost=0.84;a.pushed=true;ev(a,"s","Branch pushed, pull request #128 opened");
    wire(nid("win"),"broker","relay","git push muster/t-101-invoice-export: ref checked by the Git proxy, then forwarded to GitHub with a token the worker never sees");wire(nid("win"),"broker","meta","task state: ready to review");wire("broker","git","meta","open pull request #128");
    S.hub.push({tid:"t-101",from:"office-pc",to:"Communicator",x:"Done: tests pass (24). Pull request #128 is open"});S.inbox.unshift({id:"r1",kind:"review",title:"Ready to review: Fix the invoice export test on Windows",detail:"Tests pass (24). Pull request #128, 2 files changed",state:"open"});
    S.msgs.push({k:"agent",x:"t-101 is ready to review: tests pass (24) and pull request #128 is open."})});
}
function resolve(id,val){
  var it=S.inbox.filter(function(i){return i.id===id})[0];if(!it)return;it.state=val;
  if(it.kind==="approval"){var a=T(it.tid||"t-101");a.status="working";ev(a,"s",val==="approved"?"Approved by you":"Denied by you");
    ev(a,"c",it.tid?(val==="approved"?"Running: "+it.cmd:"Skipped it and will use a local database"):(val==="approved"?"Installing tz-mock":"Skipped the dependency and will fake the clock by hand"));
    if(window.__MAC&&!S.instant&&it.kind==="approval")later(1000,function(){if(S.step<10)step10()});wire("phone","broker","meta","approval: "+val);wire("broker",nid("win"),"meta","permission "+(val==="approved"?"granted":"denied"));
    S.msgs.push({k:"event",x:"You "+val+" the dependency request"});addAud(val+": "+it.title);S.step=Math.max(S.step,9)}
}
function merge(){
  var a=T("t-101");if(!a||a.status!=="in_review")return;a.status="merged";ev(a,"s","Pull request #128 merged");
  wire("browser","broker","meta","merge pull request #128");wire("broker","git","meta","merge pull request #128");
  S.inbox.forEach(function(i){if(i.id==="r1")i.state="done"});addAud("Merged pull request #128");S.step=Math.max(S.step,11);
  S.msgs.push({k:"agent",x:"Merged #128. Both tasks cost $1.31 in total."});
}
function ff(n){
  if(S.step>=n)return;S.instant=true;var g=0;
  while(S.step<n&&g++<80){var before=S.step;runStep();
    if(S.wiz)wizAll();
    if(S.step===9&&n>9)resolve("a1","approved");
    if(S.step===11&&n>11&&T("t-101")&&T("t-101").status==="in_review")merge();
    if(S.step===before&&!S.wiz)break}
  S.instant=false;
}

/* ---------- website: screens ---------- */
function sid(){
  if(S.stage==="landing")return "S-01";if(S.stage==="repo")return "S-03";
  if(S.view==="home")return "S-04";if(S.view==="tasks")return S.tsel?"S-06":(S.tfiles?"S-07":(S.tgit?"S-12":"S-05"));
  if(S.view==="machines")return S.wiz?"S-02":(S.msel?"S-09":"S-08");if(S.view==="settings")return S.stab==="advanced"?"S-11":"S-10";return "";
}
function route(){if(S.stage==="landing")return"";if(S.stage==="repo")return"connect";var v=S.view;if(v==="machines"&&S.wiz)return"workers/add";if(v==="tasks"&&S.tsel)return"tasks/"+S.tsel;return v==="machines"?"workers":v}
function vLanding(){
  return '<div class="bscreen"><div class="eyebrow">Muster</div><h1>Run coding agents on your own workers</h1>'+
   '<p class="lede">Chat with the communicator. It hands each task to one of your computers, and every result comes back as a pull request you can review.</p>'+
   '<div class="row"><button class="btn primary" data-a="signup">'+GITI+' Continue with GitHub</button></div><p class="muted s">You sign in with GitHub and pick one repository. No SSH keys and no tokens to copy.</p>'+
   '<div class="grid"><div class="card"><h3>Your computers stay yours</h3><p class="muted">Each computer connects out to this website. Nothing is opened on your home network.</p></div>'+
   '<div class="card"><h3>One repository, one chat</h3><p class="muted">Tell the communicator what you want. It shows you the plan before anything runs.</p></div>'+
   '<div class="card"><h3>Safe by default</h3><p class="muted">Agents work in a sandbox that cannot read your keys or personal files.</p></div></div></div>';
}
function ghAuth(){S.ghDone=true;S.repoOn=true;S.step=Math.max(S.step,3);wire("broker","git","meta","GitHub App installed on acme/shop-app only. Each task gets its own short-lived token.");addAud("Repository connected: acme/shop-app")}
function connectAcc(p){S.acc[p]={email:"you@example.com",plan:p==="claude"?"Max":"Plus",when:"just now"};wire("browser","broker","meta","vault: stored the "+(p==="claude"?"Claude":"Codex")+" session (encrypted)");addAud("Connected "+(p==="claude"?"Claude":"Codex")+" account")}
function finishSetup(){if(!S.ghDone||(!S.acc.claude&&!S.acc.codex))return;S.stage="app";S.view="home";if(window.__MAC&&!S.instant)later(800,function(){firstCheck()})}
function accName(p){return p==="claude"?"Claude":"Codex"}
function lease(t){var p=t.agent==="Codex"?"codex":"claude";return S.acc[p]?accName(p):accName(p)+" (not connected)"}
function leases(){return S.tasks.filter(function(t){return (t.status==="working"||t.status==="needs_input")&&!t.stopped&&M(t.mid)})}
function vRepo(){
  var gh=S.ghDone,cl=S.acc.claude,cx=S.acc.codex;
  function card(title,sub,pill,body){return '<div class="card conn"><div class="row" style="justify-content:space-between;flex-wrap:nowrap"><div><h3>'+title+'</h3><div class="muted s">'+sub+'</div></div>'+pill+'</div><div style="margin-top:10px">'+body+'</div></div>'}
  var ghBody;
  if(gh)ghBody='<div class="muted s">acme/shop-app · branches muster/* only · short-lived tokens</div>';
  else ghBody='<div class="perm"><b>+</b><span>Read the code in the repository you pick</span></div><div class="perm"><b>+</b><span>Create branches named muster/* and open pull requests</span></div><div class="perm"><b>&minus;</b><span>Cannot see your other repositories, settings or organization</span></div><div class="perm"><b>+</b><span>Short-lived access: each task gets a token that expires in minutes</span></div><div class="eyebrow" style="margin-top:8px">Choose one repository</div>'+["acme/shop-app","acme/website","you/notes"].map(function(r,i){return '<label class="tog"><input type="radio" name="repo" '+(i===0?"checked":"")+' disabled><span class="mono">'+r+'</span></label>'}).join("")+'<div class="row" style="margin-top:8px"><button class="btn primary" data-a="ghauth">Authorize and use acme/shop-app</button></div>';
  function agent(p,label,btn){var a=S.acc[p];return card(label,"Runs "+(p==="claude"?"Claude Code":"Codex")+" on your workers",a?'<span class="pill good">Connected</span>':'<span class="pill">Not connected</span>',a?'<div class="muted s">'+esc(a.email)+' · '+esc(a.plan)+' plan · session kept in the vault</div>':'<div class="row"><button class="btn primary" data-a="connect" data-v="'+p+'">'+btn+'</button></div>')}
  var ok=gh&&(cl||cx);
  return '<div class="bscreen"><div class="wsteps"><span class="done">1 Sign in</span><span class="done">2 First worker</span><span class="on">3 Connect</span></div><h2>Choose a repository and connect your agents</h2><p class="lede">You are signed in with GitHub. Pick the one repository agents may work in, then sign in to Claude and Codex once here. Your accounts are kept encrypted in this website\'s vault. A worker borrows a session only while a task runs, and nothing is stored on it.</p>'+
   card("GitHub","Signed in as @you. One repository, no SSH key, no personal token",gh?'<span class="pill good">Repository chosen</span>':'<span class="pill good">Signed in</span>',ghBody)+agent("claude","Claude","Sign in with Claude")+agent("codex","Codex","Sign in with ChatGPT")+
   '<div class="row"><button class="btn primary" data-a="setupdone" '+(ok?"":"disabled")+'>Continue</button><span class="muted s">'+(ok?"Ready.":"Choose a repository and connect at least one agent to continue.")+'</span></div></div>';
}
function sideNav(){
  var need=needs().length;
  var nv=NAV.map(function(x){var v=x[0];var n=v==="home"?need:0;
    return '<button data-a="nav" data-v="'+v+'" aria-label="'+x[1]+'" title="'+x[1]+'" '+(S.view===v?'aria-current="page"':"")+'><svg viewBox="0 0 24 24" aria-hidden="true">'+NAVI[v]+'</svg><span class="lbl">'+x[1]+'</span><kbd class="nk">g '+({home:"h",machines:"m",settings:"s"})[v]+'</kbd>'+(n?'<span class="badge" aria-label="'+n+' need you">'+n+'</span>':"")+'</button>'}).join("");
  return '<nav class="side" aria-label="Sections"><div class="sidetop"><i></i><span>Muster</span></div>'+nv+'<div class="sidefoot">you@example.com</div></nav>';
}
function needs(){
  var l=[];
  S.inbox.forEach(function(i){if(i.state==="open")l.push({k:i.kind,id:i.id,title:i.title,detail:i.detail,cmd:i.cmd})});
  S.tasks.forEach(function(t){if(t.status==="failed")l.push({k:"failed",id:t.id,title:"Failed: "+t.title,detail:M(t.mid).name+" · "+t.id})});
  return l;
}
function summary(){
  var need=needs().length,wk=S.tasks.filter(function(t){var s=tstate(t);return s[0]==="working"}).length,sl=S.machines.filter(function(m){return m.status==="sleeping"}).length,p=[];
  if(need)p.push('<b>'+need+' need'+(need===1?"s":"")+' you</b>');if(wk)p.push(wk+' working');if(sl)p.push(sl+(sl===1?" worker":" workers")+' asleep');
  return p.length?p.join(" · "):(S.machines.length?"Nothing needs you.":"");
}

/* ---------- live overview: progress, cost, git connection, live map, fleet ---------- */
function curStep(t){var c=t.events.filter(function(e){return e.k==="c"});return c.length?c[c.length-1].x:"Waiting to start"}
function prog(t){var s=t.status;if(t.pct!==undefined&&(s==="working"||s==="needs_input"))return t.pct;if(s==="merged"||s==="done"||s==="in_review")return 100;if(s==="queued")return 0;
  var n=t.events.filter(function(e){return e.k==="c"}).length;return Math.min(92,8+n*17+(t.ver&&t.ver.ok?18:0))}
function tcost(t){if(t.cost)return t.cost;var s=t.status;return (s==="working"||s==="needs_input")?Math.round(t.events.length*6)/100:0}
function money(x){return "$"+x.toFixed(2)}
function ktok(c){return Math.round(c*180)+"k"}
function dur(t){var n=t.events.length;return n?(Math.max(1,n*2)+" min"):"not started"}
function gitInfo(){
  var a=T("t-101"),merged=a&&a.status==="merged";
  var br=S.tasks.filter(function(t){return t.branch&&t.id!=="t-100"&&t.status!=="merged"&&t.status!=="stopped"}).length;
  var pr=S.tasks.filter(function(t){return t.status==="in_review"}).length;
  var last=S.wire.filter(function(w){return w.a==="git"||w.b==="git"})[0];
  return {sha:merged?"e7f8a90":"a1b2c3d",br:br,pr:pr,last:last}
}
var GITI='<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><circle cx="4" cy="3.5" r="1.8" fill="none" stroke="currentColor" stroke-width="1.5"/><circle cx="4" cy="12.5" r="1.8" fill="none" stroke="currentColor" stroke-width="1.5"/><circle cx="12" cy="6" r="1.8" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M4 5.3v5.4M12 7.8c0 2.6-3 2.2-8 3" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>';
function repoBar(){
  if(!S.repoOn)return '<div class="repobar warn">'+GITI+'<span><b>No repository connected.</b> Agents need one GitHub repository to work in.</span><span class="grow"></span><button class="btn sm primary" data-a="gorepo">Connect GitHub</button></div>';
  var g=gitInfo();
  return '<div class="repobar">'+GITI+'<b>acme/shop-app</b><span class="mono">main @ '+g.sha+'</span>'+st("ready","Connected to GitHub")+
   '<button class="lnk s" data-a="vault" title="Accounts live in the vault on the website">'+st(S.acc.claude?"ready":"need",S.acc.claude?"Claude "+S.acc.claude.plan:"Claude not connected")+'</button><button class="lnk s" data-a="vault">'+st(S.acc.codex?"ready":"need",S.acc.codex?"Codex "+S.acc.codex.plan:"Codex not connected")+'</button><span class="muted ell">'+g.br+' branch'+(g.br===1?"":"es")+' · '+g.pr+' PR open</span>'+
   '<span class="grow"></span><button class="btn sm" data-a="opengit">Git history</button></div>';
}
function liveMap(){
  var ms=S.machines.slice(0,3),n=Math.max(ms.length,1),r0=104,rh=58,rl=r0+(n-1)*rh,yb=rl+78,H=yb+36,svg="",host=M(S.host);
  function lit(a,b){return (S.lit[ek(a,b)]||0)>0}
  function line(x1,y1,x2,y2,cls){svg+='<line class="pedge '+cls+'" x1="'+x1+'" y1="'+y1+'" x2="'+x2+'" y2="'+y2+'"/>'}
  function lab(x,y,t,anc){svg+='<text class="gtxt m" x="'+x+'" y="'+y+'" text-anchor="'+(anc||"middle")+'" style="font-size:9px">'+t+'</text>'}
  function box(cx,cy,w,h,t,sub,cls){return '<g class="pnode '+(cls||"")+'"><rect x="'+(cx-w/2)+'" y="'+(cy-h/2)+'" width="'+w+'" height="'+h+'" rx="8"/><text x="'+cx+'" y="'+(cy-(sub?2:-4))+'" text-anchor="middle">'+esc(t)+'</text>'+(sub?'<text class="sub" x="'+cx+'" y="'+(cy+11)+'" text-anchor="middle">'+esc(sub)+'</text>':"")+'</g>'}
  var WX=200,WT=62,WB=rl+24;
  /* edges first */
  line(288,26,WX+22,WT,lit("browser","broker")?"on":"");lab(268,50,"chat","end");
  var conOn=host&&(lit("broker",nid(host.id))||lit(nid(host.id),"broker"));
  line(WX+38,86,288,86,conOn?"on":"");lab(263,80,"messages");
  ms.forEach(function(m,i){var y=r0+i*rh,k=nid(m.id),asl=m.status==="sleeping",on=run(m)>0||lit(k,"broker");
    line(102,y,WX-38,y,asl?"dir":(on?"on":""));lab(132,y-4,asl?"":(m.conn==="direct"?"direct":"relay"));
    line(10,y,8,y,"dir"+(lit(k,"git")?" on":""));});
  line(8,r0,8,yb,"dir"+(S.lit&&Object.keys(S.lit).some(function(k){return k.indexOf("git")>=0&&S.lit[k]>0})?" on":""));
  line(8,yb,20,yb,"dir");lab(14,yb+26,"code pushed straight to GitHub","start");
  line(WX,WB,WX,yb-18,"dir");lab(WX+4,(WB+yb)/2,"files","start");
  line(WX-24,WB,96,yb-14,lit("broker","git")?"on":"");
  svg+=box(WX,(WT+WB)/2,76,WB-WT,"Website","broker","hub");
  svg+=box(330,26,84,34,"You","browser · phone","");
  svg+=box(330,86,84,34,"Communicator","comm. worker","con");
  if(host)lab(330,112,"runs on "+esc(host.name),"middle");
  ms.forEach(function(m,i){var y=r0+i*rh,r=run(m),ish=host&&host.id===m.id;
    svg+=box(56,y,92,36,m.name,m.status==="sleeping"?"asleep":(r?r+" working":"idle"),(m.status==="sleeping"?"off ":"")+(ish?"con":""))});
  svg+=box(56,yb,84,34,"GitHub",S.repoOn?"connected":"not connected",S.repoOn?"":"off");
  svg+=box(WX,yb,84,34,"Storage","large files","");
  return '<div class="diagbox" style="overflow:hidden"><svg viewBox="0 0 380 '+H+'" style="min-width:0" role="img" aria-label="Live map: you, the website broker, the communicator communicator, your workers, GitHub and storage">'+svg+'</svg></div>'+
   '<div class="muted" style="font-size:11px;margin-top:4px">Solid blue = sending now. Dashed = workers push code through the Git proxy on the website, and files straight to storage. The communicator is a worker like the others, not part of the website. It runs on one of your workers or on the built-in worker, and talks to the sessions on your other workers through the website.</div>';
}
function meshHero(){
  var ms=S.machines.slice(0,5),n=Math.max(ms.length,1),host=M(S.host);
  var act=ms.map(function(m){return S.tasks.filter(function(t){return t.mid===m.id&&(t.status==="working"||t.status==="needs_input")&&!t.stopped}).slice(0,3)});
  var hs=ms.map(function(m,i){return Math.max(60,34+act[i].length*26+(act[i].length?12:0))}),tot=hs.reduce(function(a,b){return a+b},0)+Math.max(0,n-1)*12;
  var H=Math.max(340,tot+40),cy=Math.round(H/2),svg="",tops=[],yc=(H-tot)/2;
  hs.forEach(function(h,i){tops.push(yc);yc+=h+12});
  function lit(a,b){return (S.lit[ek(a,b)]||0)>0}
  function cv(x1,y1,x2,y2,cls,on,label){var mx=(x1+x2)/2,d="M"+x1+" "+y1+" C"+mx+" "+y1+" "+mx+" "+y2+" "+x2+" "+y2;
    svg+='<path class="pedge '+(cls||"")+(on?" on":"")+'" d="'+d+'"/>';
    if(on)svg+='<circle r="4" style="fill:var(--accent)"><animateMotion dur="1.4s" repeatCount="indefinite" path="'+d+'"/></circle>';
    }
  function node(x,y,w,h,t,sub,cls,extra){return '<g class="pnode '+(cls||"")+'" '+(extra||"")+'><rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" rx="9"/><text x="'+(x+w/2)+'" y="'+(y+h/2-(sub?3:-5))+'" text-anchor="middle" style="font-size:13px">'+esc(t)+'</text>'+(sub?'<text class="sub" x="'+(x+w/2)+'" y="'+(y+h/2+12)+'" text-anchor="middle" style="font-size:10px">'+esc(sub)+'</text>':"")+'</g>'}
  var CX=84,CW=190,WX=338,WW=172,GX=574,conY=28,coreY=H-14-52,mid=H/2;
  /* broker cluster */
  svg+='<rect x="'+CX+'" y="4" width="'+CW+'" height="'+(H-8)+'" rx="14" fill="none" stroke="var(--line)" stroke-dasharray="4 4"/><text class="gtxt m" x="'+(CX+12)+'" y="19" style="font-size:10px;letter-spacing:.08em">BROKER · WEBSITE</text>';
  var cOn=lit("browser","broker")||lit("broker","browser");
  cv(64,cy,CX+14,conY+26,"",cOn,"");
  var conOn=host&&(lit("broker",nid(host.id))||lit(nid(host.id),"broker"));
  cv(CX+CW/2,conY+52,CX+CW/2,cy-26,"",conOn);cv(CX+CW/2,cy+26,CX+CW/2,coreY,"",conOn);
  var ys=[];
  ms.forEach(function(m,i){var y=tops[i]+hs[i]/2,k=nid(m.id),asl=m.status==="sleeping",on=run(m)>0||lit(k,"broker");ys.push(y);
    cv(CX+CW,coreY+26,WX,y,asl?"dir":"",!asl&&on,asl?"asleep":(m.conn==="direct"?"direct":"relay"));
    cv(WX+WW,y,GX-26,y,"dir",!asl&&lit(k,"git"))});
  var gy=ys[0]||cy,sy=ys[ys.length-1]||cy+60;
  if(ys.length>1)svg+='<line class="pedge dir" x1="'+(GX-26)+'" y1="'+ys[0]+'" x2="'+(GX-26)+'" y2="'+ys[ys.length-1]+'"/>';
  cv(GX-26,gy,GX,gy,"dir");
  var by=H+4,gOn=lit("broker","git");svg+='<path class="pedge'+(gOn?" on":"")+'" d="M'+(CX+CW/2)+' '+(coreY+52)+' L'+(CX+CW/2)+' '+by+' L'+(GX+35)+' '+by+' L'+(GX+35)+' '+(sy+24)+'"/><text class="gtxt m" x="'+((CX+CW/2+GX+35)/2)+'" y="'+(by-5)+'" text-anchor="middle" style="font-size:10px">code pushed to GitHub by the broker (Git proxy)</text>';
  /* worker to worker */
  (S.peerlog||[]).reduce(function(seen,pl){var key=[pl.a,pl.b].sort().join("|");if(seen.indexOf(key)<0)seen.push(key);return seen},[]).forEach(function(key){
    var pr=key.split("|"),ia=ms.findIndex(function(m){return m.id===pr[0]}),ib=ms.findIndex(function(m){return m.id===pr[1]});if(ia<0||ib<0)return;
    var xr=WX+WW,ya=ys[ia],yb=ys[ib],d="M"+xr+" "+ya+" C"+(xr+34)+" "+ya+" "+(xr+34)+" "+yb+" "+xr+" "+yb,on=(S.lit[ek(nid(pr[0]),nid(pr[1]))]||0)>0,my=(ya+yb)/2;
    svg+='<path class="pedge'+(on?" on":"")+'" d="'+d+'" style="stroke-width:'+(on?3:1.6)+'"/>';
    if(on)svg+='<circle r="4" style="fill:var(--accent)"><animateMotion dur="1.1s" repeatCount="indefinite" path="'+d+'"/></circle>';
    svg+='<circle cx="'+(xr+26)+'" cy="'+my+'" r="10" style="fill:var(--surface);stroke:var(--accent);stroke-width:1.5"/><text x="'+(xr+26)+'" y="'+(my+4)+'" text-anchor="middle" style="font-size:11px;fill:var(--accent)">&#8596;</text>'});
  /* nodes */
  svg+=node(0,cy-26,64,52,"You","browser","");
  svg+=node(CX+14,conY,CW-28,52,"Communicator","main session","con");
  svg+=node(CX+14,coreY,CW-28,52,"Broker","relay · policy · audit","hub");
  svg+=node(CX+14,cy-26,CW-28,52,"Vault",(S.acc.claude?"Claude":"Claude off")+" · "+(S.acc.codex?"Codex":"Codex off")+" · GitHub","vault",'data-a="vault" style="cursor:pointer"');
  ms.forEach(function(m,i){var top=tops[i],h=hs[i],asl=m.status==="sleeping",sess=act[i],need=sess.some(function(t){return t.status==="needs_input"});
    svg+='<g class="pnode '+(asl?"off":(need?"need":""))+'"><rect x="'+WX+'" y="'+top+'" width="'+WW+'" height="'+h+'" rx="9"/><g data-a="mopen" data-v="'+m.id+'" style="cursor:pointer"><text x="'+(WX+12)+'" y="'+(top+20)+'" style="font-size:13px">'+esc(m.name)+(m.context?'<tspan class="sub" style="font-size:10px;font-weight:400;fill:var(--text-2)"> · '+esc(m.context.role)+'</tspan>':'')+'</text></g>';
    if(asl)svg+='<text class="sub" x="'+(WX+12)+'" y="'+(top+38)+'" style="font-size:10px">asleep · '+esc(m.os)+'</text>';
    else if(!sess.length)svg+='<text class="sub" x="'+(WX+12)+'" y="'+(top+38)+'" style="font-size:10px">idle · '+esc(m.os)+'</text>';
    sess.forEach(function(t,k){var ry=top+34+k*26,pc=prog(t),col=t.status==="needs_input"?"var(--warn)":"var(--accent)";
      svg+='<g data-a="open" data-v="'+t.id+'" style="cursor:pointer"><rect x="'+(WX+6)+'" y="'+(ry-11)+'" width="'+(WW-12)+'" height="24" rx="5" style="fill:transparent;stroke:none"/><circle cx="'+(WX+16)+'" cy="'+(ry-1)+'" r="3.5" style="fill:'+col+'"/><text x="'+(WX+26)+'" y="'+(ry+2)+'" style="font-size:11px;font-weight:500">'+esc(t.id)+' '+esc(t.short||t.title).slice(0,17)+'</text><text x="'+(WX+WW-12)+'" y="'+(ry+2)+'" text-anchor="end" style="font-size:9px;font-weight:600;fill:var(--text-2)">'+(t.agent==="Codex"?"X":"C")+'</text><rect x="'+(WX+26)+'" y="'+(ry+6)+'" width="'+(WW-48)+'" height="3" rx="1.5" style="fill:var(--line)"/><rect x="'+(WX+26)+'" y="'+(ry+6)+'" width="'+Math.round((WW-48)*pc/100)+'" height="3" rx="1.5" style="fill:'+col+'"/></g>'});
    if(sess.length&&!asl){var lp=sess[0].agent==="Codex"?"Codex":"Claude",lm=4+((parseInt(sess[0].id.slice(2),10)*7+sess[0].events.length*2)%11);svg+='<text class="sub" x="'+(WX+12)+'" y="'+(top+h-6)+'" style="font-size:9px;fill:var(--warn)">lease &middot; '+lp+' &middot; '+lm+' min</text>'}
    svg+='</g>'});
  if(!ms.length)svg+=node(WX,cy-30,WW,60,"No workers yet","connect one in Workers","off");
  svg+=node(GX,gy-24,70,48,"Storage","worker areas","");
  svg+=node(GX,sy-24,70,48,"GitHub",S.repoOn?"connected":"not linked",S.repoOn?"":"off");
  return '<div class="diagbox" style="overflow:hidden"><svg viewBox="0 0 646 '+(H+12)+'" style="min-width:0" role="img" aria-label="Graph: you, the communicator session and the broker, the workers with their agent sessions, GitHub and storage">'+svg+'</svg></div>';
}
function peerPanel(){
  var L=(S.peerlog||[]).slice(-4);
  if(!L.length)return "";
  return '<div class="peerbox"><div class="eyebrow" style="margin-bottom:6px">Worker to worker, right now</div>'+L.map(function(p,i){var a=M(p.a),b=M(p.b),last=i===L.length-1;
   return '<div class="peerrow'+(last?" now":"")+'"><span class="mono s"><b>'+esc(a?a.name:p.a)+'</b> &rarr; <b>'+esc(b?b.name:p.b)+'</b></span><span class="peerb">'+esc(p.x)+(last?'<i class="cur">&#9613;</i>':"")+'</span></div>'}).join("")+'</div>'}
function agentFeed(){
  var items=S.hub.slice(-5).reverse();
  var rows=items.length?items.map(function(h){return '<div class="msgrow"><span class="mono muted">'+esc(h.tid)+'</span><span><b>'+esc(h.from||"")+'</b> → <b>'+esc(h.to||"")+'</b><br><span class="muted">'+esc(h.x)+'</span></span></div>'}).join(""):'<div class="muted s">No agent messages yet. When tasks start, the communicator and the workers message each other here.</div>';
  return '<div><div class="eyebrow" style="margin-bottom:4px">Agents talking to each other</div><div class="card" style="padding:8px 10px">'+rows+'</div></div>';
}
function gitMini(){
  var a=T("t-101"),b=T("t-102"),g=gitInfo(),merged=a&&a.status==="merged";
  var rows='<div class="gm"><span class="gd"></span><b>main</b><span class="mono muted">'+g.sha+'</span></div>';
  [a,b].forEach(function(t){if(!t)return;var tp=tstate(t);
    var info=t.pr?('pull request '+t.pr+(t.status==="merged"?" merged":" open")):(t.id==="t-102"?(t.status==="done"?"files only, no pull request":"working"):(t.pushed?"pushed":"working"));
    rows+='<div class="gm br"><span class="gd b"></span><span class="mono ell">'+esc(t.branch)+'</span>'+st(tp[0],tp[1])+'</div><div class="muted s gmi">'+esc(M(t.mid).name)+' · '+esc(info)+'</div>'});
  return '<div><div class="eyebrow" style="margin-bottom:4px">Git, as the agents see it</div><div class="card" style="padding:8px 10px">'+(S.repoOn?rows:'<div class="muted s">Connect a repository first.</div>')+'<button class="btn sm" style="margin-top:6px" data-a="opengit">Open full Git history</button></div></div>';
}
function fleet(){
  if(!S.machines.length)return '<div class="empty" style="padding:12px"><p>No workers yet.</p></div>';
  return S.machines.map(function(m){
    var mine=S.tasks.filter(function(t){return t.mid===m.id&&(t.status==="working"||t.status==="needs_input"||t.status==="in_review"||t.status==="queued")});
    var l=load(m),asl=m.status==="sleeping";
    var rows=mine.length?mine.map(function(t){var tp=tstate(t);
      return '<div class="ltask"><div class="row" style="justify-content:space-between;gap:6px"><button class="lnk ell" data-a="open" data-v="'+t.id+'"><span class="mono">'+esc(t.id)+'</span> '+esc(t.title)+'</button>'+st(tp[0],tp[1])+'</div>'+
        '<div class="bar"><div style="width:'+prog(t)+'%"></div></div><div class="muted s ell">'+esc(curStep(t))+'</div><div class="muted s">'+esc(t.agent)+' · '+money(tcost(t))+' · '+ktok(tcost(t))+' tokens · '+dur(t)+'</div></div>'}).join(""):
      '<div class="muted s">'+(asl?'Asleep. Last seen '+esc(m.seen)+'. Nothing is lost.':'Idle. Ready for a task.')+'</div>';
    return '<div class="lane"><div class="row" style="justify-content:space-between"><button class="lnk" data-a="mopen" data-v="'+m.id+'"><b>'+esc(m.name)+'</b></button>'+mpill(m)+'</div>'+
      '<div class="muted s">'+esc(m.os)+' · '+(asl?"offline":(m.conn==="direct"?"direct":"via the website"))+(S.host===m.id?' · chat runs here':"")+'</div>'+rows+
      '<div class="mm"><span>CPU</span><div class="bar"><div style="width:'+l.cpu+'%"></div></div><span>'+l.cpu+'%</span><span>Memory</span><div class="bar"><div style="width:'+l.mem+'%"></div></div><span>'+l.mem+'%</span></div></div>'}).join("");
}
function tiles(){
  var c={need:0,working:0,ready:0,failed:0};S.tasks.forEach(function(t){var k=tstate(t)[0];if(c[k]!==undefined)c[k]++});
  var merged=S.tasks.filter(function(t){return t.status==="merged"}).length;
  var cost=0;S.tasks.forEach(function(t){cost+=tcost(t)});
  function tl(n,l,k){return '<div class="tile">'+(k?'<span class="st '+k+'" style="gap:0">':'<span>')+'</span><b>'+n+'</b><span>'+l+'</span></div>'}
  return '<div class="tiles">'+tl(c.need+c.failed,"Need you")+tl(c.working,"Working")+tl(c.ready,"Ready")+tl(merged,"Merged")+'</div>'+
    '<div class="tiles t2"><div class="tile"><b>'+money(cost)+'</b><span>Spent today</span></div><div class="tile"><b>'+ktok(cost)+'</b><span>Tokens today</span></div><div class="tile"><b>'+S.machines.filter(function(m){return m.status==="online"}).length+'/'+S.machines.length+'</b><span>Workers online</span></div></div>';
}
function livePanel(){
  return '<aside class="live" aria-label="Live overview"><h3 style="margin:0">Live</h3>'+tiles()+''+agentFeed()+gitMini()+'<div><div class="eyebrow" style="margin-bottom:4px">Your workers, live</div><div style="display:flex;flex-direction:column;gap:8px">'+fleet()+'</div></div></aside>';
}
function needRows(){
  return needs().map(function(n){
    var acts=n.k==="approval"?'<button class="btn sm good" data-a="ok" data-v="'+n.id+'">Approve</button><button class="btn sm bad" data-a="no" data-v="'+n.id+'">Deny</button>':(n.k==="review"?'<button class="btn sm primary" data-a="open" data-v="t-101" data-w="changes">Review</button>':'<button class="btn sm" data-a="open" data-v="'+n.id+'">Open</button>');
    return '<div class="nrow">'+st(n.k==="failed"?"failed":(n.k==="review"?"ready":"need"),n.k==="failed"?"Failed":(n.k==="review"?"Ready to review":"Needs you"))+'<div class="grow" style="min-width:0"><b>'+esc(n.title.replace(/^(Approve: |Ready to review: |Failed: )/,""))+'</b><div class="muted s">'+esc(n.detail)+'</div>'+(n.cmd?'<div class="code" style="margin-top:6px">'+esc(n.cmd)+'</div>':"")+'</div><div class="row" style="flex-wrap:nowrap">'+acts+'</div></div>'}).join("")}
function trow(t){
  var m=M(t.mid),tp=tstate(t);
  return '<div class="trow'+(S.tsel===t.id?' sel':'')+'"><div>'+st(tp[0],tp[1])+'</div><button class="lnk tt" data-a="open" data-v="'+t.id+'"><b class="ell">'+esc(t.title)+'</b><span class="muted s ell">'+esc(curStep(t))+'</span></button><div class="mono s ell">'+esc(m?m.name:"")+'</div><div class="mono s">'+money(tcost(t))+'</div><div><div class="bar"><div style="width:'+prog(t)+'%"></div></div></div></div>'}
function tgroup(title,list,empty){
  return '<section class="tgroup"><div class="tgh"><h3>'+title+'</h3><span class="pill">'+list.length+'</span></div>'+(list.length?list.map(trow).join(""):'<div class="muted s" style="padding:12px">'+empty+'</div>')+'</section>'}
function vHome(){
  var h=M(S.host);
  if(!h)return (S.tgit?vGit():'')+'<div class="pad"><h2>Home</h2><div class="empty"><p><b>No workers yet.</b></p><p>Connect your first computer to start. The communicator runs on one of your computers.</p><div class="row" style="justify-content:center;margin-top:12px"><button class="btn primary" data-a="addm">Get a connection code</button></div></div></div>';
  var asleep=h.status==="sleeping";
  var wk=S.tasks.filter(function(t){var k=tstate(t)[0];return (k==="working"||k==="asleep")&&t.status!=="merged"&&t.status!=="done"&&t.status!=="in_review"});
  var rv=S.tasks.filter(function(t){return t.status==="in_review"});
  var rc=S.tasks.filter(function(t){return t.status==="merged"||t.status==="done"});
  var nl=needs();
  var ask='<div style="position:relative">'+mentionPop()+'<div class="askbar"><input id="cin" type="text" placeholder="'+(asleep?"The communicator is asleep on "+esc(h.name):"Ask the communicator to do something…")+'" value="'+esc(S.draft)+'" '+(asleep?"disabled":"")+' aria-label="Ask the communicator"><button class="btn primary" data-a="send" aria-label="Send" title="Send" style="width:36px;padding:0" '+(asleep?"disabled":"")+'><svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" style="pointer-events:none"><path d="M8 13V3M3.5 7.5 8 3l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg></button></div></div>'+
    '';
  var needSec=nl.length?'<section class="tgroup need"><div class="tgh"><h3>Needs you</h3><span class="pill warn">'+nl.length+'</span></div><div style="padding:8px;display:flex;flex-direction:column;gap:8px">'+needRows()+'</div></section>':"";
  var graph=S.tasks.length?'<section class="tgroup"><div class="tgh"><h3>Your workers</h3><span class="pill">live</span><span class="grow"></span><span class="muted s">Click a task to open it</span></div><div style="padding:10px">'+meshHero()+'</div></section>':"";
  var G={need:[],work:[],rev:[],done:[],other:[]};
  S.tasks.forEach(function(t){var k=tstate(t)[0];
    if(k==="need"||k==="failed")G.need.push(t);else if(t.status==="in_review")G.rev.push(t);else if(t.status==="merged"||t.status==="done")G.done.push(t);else if(k==="working"||k==="asleep")G.work.push(t);else G.other.push(t)});
  var list=S.tasks.length?(G.rev.length?tgroup("Ready for review",G.rev,""):"")+(G.done.length?tgroup("Done",G.done,""):"")+(G.other.length?tgroup("Stopped or waiting",G.other,""):""):'<div class="empty"><p><b>No tasks yet.</b></p><p>Ask the communicator on the right. Each request becomes a task here.</p></div>';
  return '<div class="home wb"><div class="hmain wbmain"><div><h2>Home</h2><div class="sum" role="status" aria-atomic="true">'+summary()+'</div></div>'+graph+list+'</div>'+ctxPanel(asleep,h,ask)+'</div>';
}
/* approvals live in the right panel, pinned to its top, so they are visible without scrolling whatever the panel shows */
/* like an agent CLI permission prompt: one request at a time, popped up right above the chat box */
function needDock(){var nl=needs();if(!nl.length)return "";var n=nl[0];
  var acts=n.k==="approval"?'<button class="btn sm good" data-a="ok" data-v="'+n.id+'">Approve</button><button class="btn sm bad" data-a="no" data-v="'+n.id+'">Deny</button>':(n.k==="review"?'<button class="btn sm primary" data-a="open" data-v="t-101" data-w="changes">Review</button>':'<button class="btn sm" data-a="open" data-v="'+n.id+'">Open</button>');
  return '<div class="needpop" role="alertdialog" aria-label="Needs you" style="border:1px solid var(--st-needs);background:var(--bg-raised);border-radius:10px;padding:10px 12px;display:flex;flex-direction:column;gap:6px;box-shadow:var(--shadow-1);margin-bottom:8px"><div class="row" style="gap:6px;flex-wrap:nowrap">'+st(n.k==="failed"?"failed":(n.k==="review"?"ready":"need"),n.k==="approval"?"Allow this?":(n.k==="review"?"Ready to review":"Failed"))+'<span class="grow"></span>'+(nl.length>1?'<span class="muted s">1 of '+nl.length+'</span>':"")+'</div><b class="s">'+esc(n.title.replace(/^(Approve: |Ready to review: |Failed: )/,""))+'</b><div class="muted s">'+esc(n.detail)+'</div>'+(n.cmd?'<div class="code" style="white-space:pre-wrap">'+esc(n.cmd)+'</div>':"")+'<div class="row">'+acts+'<span class="muted s">'+(n.k==="approval"?"The task waits for you.":"")+'</span></div></div>'}
function needFoot(nd){return nd?'<div style="position:sticky;bottom:0;z-index:4;padding:10px 12px 2px;background:var(--bg-surface);border-top:1px solid var(--border-1)">'+nd+'</div>':""}
function ctxPanel(asleep,h,ask){
  var nd=needDock();
  var back='<div class="row" style="padding:10px 12px 0"><button class="btn sm ghost" data-a="back">&larr; Communicator</button></div>';
  if(S.tsel&&T(S.tsel))return '<aside class="wbctx" aria-label="Task">'+vTask(T(S.tsel)).replace("&larr; All tasks","&larr; Communicator")+needFoot(nd)+'</aside>';
  if(S.tgit)return '<aside class="wbctx" aria-label="Git history">'+back+vGit()+needFoot(nd)+'</aside>';
  if(S.tfiles)return '<aside class="wbctx" aria-label="All files">'+back+vAllFiles("").replace("<h2>Tasks</h2>","<h2>All files</h2>")+needFoot(nd)+'</aside>';
  var tab=S.pt==="activity"?"activity":(S.pt==="accounts"?"accounts":"chat");
  var tabs='<div class="stabs" style="padding:10px 12px 0"><button class="chip" data-a="pt" data-v="chat" aria-pressed="'+(tab==="chat")+'">Communicator</button><button class="chip" data-a="pt" data-v="activity" aria-pressed="'+(tab==="activity")+'">Activity</button><button class="chip" data-a="pt" data-v="accounts" aria-pressed="'+(tab==="accounts")+'">Accounts</button><span class="grow"></span>'+(asleep?st("asleep","Asleep"):"")+'</div>';
  if(tab==="accounts")if(tab==="accounts"&&nd)return '<aside class="wbctx" aria-label="Accounts">'+tabs+'<div class="hmsgs" style="padding:12px;display:flex;flex-direction:column;gap:12px">'+setConnections()+'</div>'+needFoot(nd)+'</aside>';
  if(tab==="accounts")return '<aside class="wbctx" aria-label="Accounts">'+tabs+'<div class="hmsgs" style="padding:12px;display:flex;flex-direction:column;gap:12px"><p class="muted s" style="margin:0">You sign in once, here. The vault keeps these accounts encrypted. A worker only borrows a short lease for one task. It stores no login of its own.</p>'+setConnections()+'</div></aside>';
  var body=tab==="chat"?'<div class="msgs hmsgs" id="msgs">'+(S.msgs.length?S.msgs.map(vMsg).join(""):'<div class="muted s" style="padding:12px">Say what you want done. The communicator splits it into tasks and gives each one to a worker. Type @worker-1 to talk to one worker.</div>')+(S.typing?'<div class="ev">Communicator is typing…</div>':"")+'</div>':'<div class="hmsgs" style="padding:6px 12px">'+(S.hub.length?actFeed():'<div class="muted s" style="padding:12px">No agent messages yet.</div>')+'</div>';
  return '<aside class="wbctx" aria-label="Communicator">'+tabs+body+'<div class="askdock">'+nd+ask+'</div></aside>';
}
function actFeed(){
  return S.hub.slice(-8).reverse().map(function(h,i){var peer=h.from!=="Communicator"&&h.to!=="Communicator"&&h.from!=="You"&&h.to!=="You";
    return '<div class="actrow'+(i===0?" now":"")+'"><span class="actwho mono s">'+(peer?'<b>'+esc(h.from)+'</b> &#8596; <b>'+esc(h.to)+'</b>':'<b>'+esc(h.from||"")+'</b> &rarr; <b>'+esc(h.to||"")+'</b>')+'</span><span class="actx">'+esc(h.x)+'</span></div>'}).join("")}
function vChat(){
  var h=M(S.host);
  if(!h)return '<div class="pad"><h2>Communicator</h2><div class="empty"><p><b>No workers yet.</b></p><p>Connect your first computer to start. The assistant runs on one of your computers.</p><div class="row" style="justify-content:center;margin-top:10px"><button class="btn primary" data-a="addm">Get a connection code</button></div></div></div>';
  var asleep=h.status==="sleeping";
  var nl=needs();
  var strip='<div class="needs"><div class="sum" role="status" aria-atomic="true">'+summary()+'</div>'+nl.map(function(n){
    var acts=n.k==="approval"?'<button class="btn sm good" data-a="ok" data-v="'+n.id+'">Approve</button><button class="btn sm bad" data-a="no" data-v="'+n.id+'">Deny</button>':(n.k==="review"?'<button class="btn sm primary" data-a="open" data-v="t-101" data-w="changes">Review</button>':'<button class="btn sm" data-a="open" data-v="'+n.id+'">Open</button>');
    return '<div class="nrow">'+st(n.k==="failed"?"failed":(n.k==="review"?"ready":"need"),n.k==="failed"?"Failed":(n.k==="review"?"Ready to review":"Needs you"))+'<div class="grow"><b>'+esc(n.title.replace(/^(Approve: |Ready to review: |Failed: )/,""))+'</b><div class="muted" style="font-size:12px">'+esc(n.detail)+'</div>'+(n.cmd?'<div class="code" style="margin-top:4px">'+esc(n.cmd)+'</div>':"")+'</div><div class="row">'+acts+'</div></div>'}).join("")+'</div>';
  var head='<div class="chead"><div><b>Chat</b> <span class="muted">with the communicator, a communicator worker</span></div><div class="row">'+st(asleep?"asleep":"ready","Runs on "+h.name+(asleep?" · asleep":""))+'</div></div>';
  var body;
  if(asleep){body='<div class="msgs"><div class="notice"><b>The chat runs on '+esc(h.name)+', which is asleep.</b><p style="margin-top:4px">The conversation is stored on that worker, so you cannot read it until it wakes. Tasks on your other workers keep running.</p><div class="row" style="margin-top:8px">'+(altHost()?'<button class="btn sm" data-a="newchat">Start a new chat on '+esc(altHost().name)+'</button>':"")+'<button class="btn sm demo-only" data-a="lid" data-v="'+h.id+'">Wake '+esc(h.name)+'</button></div></div></div>'}
  else body='<div class="msgs" id="msgs">'+S.msgs.map(vMsg).join("")+(S.typing?'<div class="ev">Communicator is typing…</div>':"")+'</div>';
  var chips=asleep?"":'<div class="row">'+(S.step>=4&&S.step<6?'<button class="chip" data-a="chip" data-v="'+esc(PROMPT)+'">Fix the Windows export test and render previews</button>':"")+'<button class="chip" data-a="chip" data-v="Which workers are online?">Which workers are online?</button></div>';
  var comp='<div class="composer" style="position:relative">'+mentionPop()+chips+'<div class="line"><input id="cin" type="text" placeholder="'+(asleep?"Chat is unavailable while its worker sleeps":"Tell the assistant what you want done")+'" value="'+esc(S.draft)+'" '+(asleep?"disabled":"")+' aria-label="Message"><button class="btn primary" data-a="send" '+(asleep?"disabled":"")+'>Send</button></div></div>';
  return '<div class="home">'+strip+'<div class="chat" style="flex:1;min-height:0">'+head+body+comp+'</div></div>';
}
function vMsg(m){
  if(m.k==="user")return '<div class="m user">'+esc(m.x).replace(/^(@[\w-]+)/,'<span class="mention">$1</span>')+'</div>';
  if(m.k==="worker")return '<div class="m agent wk"><b>'+esc(m.who)+'</b>'+esc(m.x)+'</div>';
  if(m.k==="agent")return '<div class="m agent"><b>Communicator</b>'+esc(m.x)+'</div>';
  if(m.k==="event")return '<div class="ev">'+esc(m.x)+'</div>';
  /* task refs are not drawn in the chat: workers and their sessions live on the graph (click a node for detail) */
  if(m.k==="ref")return "";
  if(m.k==="plan"){var p=S.plan;if(!p)return"";
    if(S.approved)return '<div class="ev">Plan approved: '+p.length+' tasks started. See them on the graph.</div>';
    return '<div class="m plan"><div class="eyebrow">Proposed plan · '+p.length+' tasks</div>'+p.map(function(t){
      return '<div class="ptask"><b>'+esc(t.id)+' · '+esc(t.title)+'</b><div class="kv"><span>Runs on</span><span>'+esc(M(t.mid).name)+' <span class="muted">· '+esc(t.why)+'</span></span><span>Agent</span><span>'+esc(t.agent)+'</span><span>Changes only</span><span class="mono">'+esc(t.owned.join("  "))+'</span><span>Done when</span><span class="mono">'+esc(t.accept)+'</span><span>Budget</span><span>'+esc(t.budget)+'</span></div></div>'}).join("")+
      '<div class="note" style="margin-top:8px">The tasks change different files, so they can run at the same time.</div><div class="row" style="margin-top:8px"><button class="btn primary" data-a="approve" '+(S.approved?"disabled":"")+'>'+(S.approved?"Approved":"Approve and run")+'</button><button class="btn" data-a="nope" '+(S.approved?"disabled":"")+'>Change the plan</button></div></div>'}
  return "";
}
function groupRank(t){var k=tstate(t)[0];return {need:0,failed:0,ready:1,working:2,asleep:2,offline:3}[k]+(t.status==="merged"||t.status==="done"?1:0)}
function vTasks(){
  if(S.tsel){var t=T(S.tsel);if(t)return vTask(t)}
  var seg='<div class="stabs"><button class="chip" data-a="tseg" data-v="tasks" aria-pressed="'+(!S.tfiles&&!S.tgit)+'">Tasks</button><button class="chip" data-a="tseg" data-v="git" aria-pressed="'+S.tgit+'">Git history</button><button class="chip" data-a="tseg" data-v="files" aria-pressed="'+S.tfiles+'">All files</button></div>';
  if(S.tfiles)return vAllFiles(seg);
  if(S.tgit)return vGit(seg);
  var G={need:[],work:[],rev:[],done:[],other:[]};
  S.tasks.forEach(function(t){var k=tstate(t)[0];
    if(k==="need"||k==="failed")G.need.push(t);else if(t.status==="in_review")G.rev.push(t);else if(t.status==="merged"||t.status==="done")G.done.push(t);else if(k==="working"||k==="asleep")G.work.push(t);else G.other.push(t)});
  var list=S.tasks.length?(G.need.length?tgroup("Needs you",G.need,""):"")+(G.work.length?tgroup("Working",G.work,""):"")+(G.rev.length?tgroup("Ready for review",G.rev,""):"")+(G.done.length?tgroup("Done",G.done,""):"")+(G.other.length?tgroup("Stopped or waiting",G.other,""):""):
    '<div class="empty"><p><b>No tasks yet.</b></p><p>Ask the communicator for something on Home. Each request becomes a task here.</p></div>';
  var dec=S.decisions.length?S.decisions.map(function(d){return '<li>'+esc(d)+'</li>'}).join(""):'<li class="muted">No decisions yet. Every agent reads this list, so one answer is shared.</li>';
  return '<div class="pad"><h2>Tasks</h2>'+seg+'<div style="display:flex;flex-direction:column;gap:14px">'+list+'</div><div class="card soft"><h3>Decisions so far</h3><ul style="margin:6px 0 0;padding-left:18px;display:flex;flex-direction:column;gap:4px">'+dec+'</ul></div></div>';
}
function commitMsgs(t){
  if(t.id==="t-101")return t.pushed?["fix: format dates in utc","add: regression test"]:[];
  if(t.id==="t-102")return t.status==="done"?["add: preview script"]:[];
  var out=[];t.events.forEach(function(e){if(e.k!=="c")return;var m=/^(Wrote|Added|Fixed|Patched|Rendered|Started|Pulled)\s+(.*)$/.exec(e.x);if(!m)return;
    var v={Wrote:"add",Added:"add",Fixed:"fix",Patched:"fix",Rendered:"add",Started:"add",Pulled:"update"}[m[1]];var s=m[2].replace(/\s*\(.*\)\s*$/,"").replace(/\.$/,"").toLowerCase();out.push(v+": "+s.slice(0,40))});
  return out.slice(-3);
}
function sha7(s){var h=0;for(var i=0;i<s.length;i++)h=(h*31+s.charCodeAt(i))>>>0;return ("0000000"+h.toString(16)).slice(-7)}
function vGit(){
  var base=["initial commit","add: invoice export","fix: cart rounding","add: export tests","update: ci"],rows=[],i;
  base.forEach(function(m,k){rows.push({lane:0,msg:m,t:k,sha:sha7(m)})});
  var lanes=[],ts=S.tasks.filter(function(t){return t.branch&&t.id!=="t-100"&&t.status!=="queued"});
  ts.forEach(function(t,n){
    var ms=commitMsgs(t),merged=t.status==="merged",ln=n+1,top=4;
    if(!ms.length&&!merged&&t.status!=="working"&&t.status!=="needs_input")return;
    ms.forEach(function(m,j){top=5+n*.3+j;rows.push({lane:ln,msg:m,t:top,sha:sha7(t.id+m)})});
    if(!ms.length){top=5+n*.3;rows.push({lane:ln,msg:"working: "+curStep(t).slice(0,30),t:top,sha:"-------"})}
    var info={lane:ln,t:t,head:top,merged:merged};
    if(merged){var mm=(t.title.toLowerCase().indexOf("node")>=0?"update: node 22":"fix: invoice export dates")+" ("+t.pr+")";rows.push({lane:0,msg:mm,t:top+1+n*.3,sha:sha7(mm),mergeOf:ln});info.mergeT=top+1+n*.3}
    lanes.push(info)});
  rows.sort(function(a,b){return b.t-a.t});
  var RH=30,X0=16,DX=18,nl=lanes.length,TX=X0+(nl+1)*DX+14,H=rows.length*RH+16,svg="",COL=["var(--text-3)","var(--accent)","var(--st-asleep)","var(--st-ready)","var(--st-needs)","var(--st-working)"];
  function yOf(t){for(var k=0;k<rows.length;k++)if(rows[k].t===t)return 12+k*RH;return null}
  function yNear(t){var best=0,bd=1e9;rows.forEach(function(r,k){var d=Math.abs(r.t-t);if(d<bd){bd=d;best=k}});return 12+best*RH}
  svg+='<line x1="'+X0+'" y1="12" x2="'+X0+'" y2="'+(H-16)+'" stroke="'+COL[0]+'" stroke-width="2"/>';
  lanes.forEach(function(L){var x=X0+L.lane*DX,c=COL[1+(L.lane-1)%5],yf=yOf(4),yt=yNear(L.merged?L.mergeT:L.head);
    var ytop=L.merged?yt:yNear(L.head);
    svg+='<path d="M'+X0+' '+yf+' C'+X0+' '+(yf-14)+' '+x+' '+(yf-4)+' '+x+' '+(yf-16)+' L'+x+' '+(ytop+(L.merged?14:0))+(L.merged?' C'+x+' '+(ytop+4)+' '+X0+' '+(ytop+10)+' '+X0+' '+ytop:"")+'" fill="none" stroke="'+c+'" stroke-width="2"'+(L.t.status==="working"||L.t.status==="needs_input"?' stroke-dasharray="0"':'')+'/>'});
  rows.forEach(function(r,k){var y=12+k*RH,L=lanes.filter(function(l){return l.lane===r.lane})[0],x=X0+r.lane*DX,c=r.lane?COL[1+(r.lane-1)%5]:COL[0],head=L&&!L.merged&&k===rows.indexOf(rows.filter(function(q){return q.lane===r.lane})[0]);
    svg+='<circle cx="'+x+'" cy="'+y+'" r="'+(head?6:4.5)+'" fill="'+(head?'var(--bg-canvas)':c)+'" stroke="'+c+'" stroke-width="2"/>';
    svg+='<text x="'+TX+'" y="'+(y+4)+'" style="font-size:12px;fill:var(--text-1);font-family:var(--f-mono)">'+esc(r.msg)+'</text>';
    if(!head)svg+='<text x="528" y="'+(y+4)+'" text-anchor="end" style="font-size:11px;fill:var(--text-3);font-family:var(--f-mono)">'+r.sha+'</text>';
    if(head){var tg=L.t.id,w=46;svg+='<rect x="'+(528-w)+'" y="'+(y-9)+'" width="'+w+'" height="18" rx="9" fill="none" stroke="'+c+'"><title>'+esc(L.t.branch)+'</title></rect><text x="'+(528-w/2)+'" y="'+(y+4)+'" text-anchor="middle" style="font-size:11px;fill:'+c+';font-family:var(--f-mono)">'+esc(tg)+'</text>'}
    if(r.lane===0&&k===0){var mx=482;svg+='<rect x="'+mx+'" y="'+(y-9)+'" width="46" height="18" rx="9" fill="var(--accent-bg)" stroke="var(--accent)"/><text x="'+(mx+8)+'" y="'+(y+4)+'" style="font-size:11px;fill:var(--accent);font-family:var(--f-mono)">main</text>'}});
  var open=lanes.filter(function(l){return !l.merged&&l.t.pr}).length;
  return '<div class="pad"><h2>Git history</h2><p class="muted s">acme/shop-app. main is protected. Each task has its own branch and comes back as a pull request. Newest on top.'+(open?' '+open+' pull request'+(open===1?'':'s')+' open.':'')+'</p>'+
   (rows.length<=5?'<div class="empty"><p><b>Only main so far.</b></p><p>Task branches appear here when a task starts.</p></div>':"")+
   '<div class="gbox" style="padding:8px 0"><svg viewBox="0 0 540 '+H+'" style="min-width:0" role="img" aria-label="Git history, newest commit on top, one lane per task branch">'+svg+'</svg></div></div>';
}
function vAllFiles(seg){
  var all=[];S.tasks.forEach(function(t){t.arts.forEach(function(a){all.push({t:t.id,a:a})})});
  var rows=all.length?all.map(function(r){return '<tr><td class="mono">'+esc(r.t)+'/'+esc(r.a.p)+'</td><td>'+r.a.s+'</td><td class="mono muted">'+esc(r.a.h)+'</td></tr>'}).join(""):'<tr><td colspan="3" class="muted">Nothing here yet. Files appear when a task finishes.</td></tr>';
  return '<div class="pad"><h2>Tasks</h2>'+seg+'<p class="muted" style="max-width:62ch">Large files live here, not in Git. Each task saves its files when it finishes, so nothing is edited in place.</p>'+
    '<div class="grid"><div class="card"><h3>Storage</h3><div class="kv" style="margin-top:6px"><span>Where</span><span>Your own storage bucket</span><span>Used</span><span>'+(all.length?"92 MB":"0 MB")+'</span></div></div>'+
    '<div class="card"><h3>Git and large files stay apart</h3><p class="muted" style="font-size:13px;margin-top:6px">Git holds your source. Large files are saved separately and shown read-only at .muster/files/. No file is in both.</p></div></div>'+
    '<div class="card"><div style="overflow-x:auto"><table style="border-collapse:collapse;width:100%;min-width:420px"><thead><tr><th style="text-align:left;padding:6px 8px" class="eyebrow">File</th><th style="text-align:left;padding:6px 8px" class="eyebrow">Size</th><th style="text-align:left;padding:6px 8px" class="eyebrow">Fingerprint</th></tr></thead><tbody>'+rows.replace(/<td/g,'<td style="padding:6px 8px;border-top:1px solid var(--line)"')+'</tbody></table></div></div></div>';
}
function vTask(t){
  var m=M(t.mid),asleep=m.status==="sleeping";
  var tabs=[["conversation","Conversation"],["screen","Screen"],["changes","Changes"],["files","Files"],["details","Details"]].map(function(x){return '<button class="chip" data-a="ttab" data-v="'+x[0]+'" aria-pressed="'+(S.ttab===x[0])+'">'+x[1]+'</button>'}).join("");
  var body="";
  if(S.ttab==="conversation"){
    var tl=t.events.map(function(e){
      if(e.k==="c"&&asleep)return '<div class="e hid"><span class="t">'+e.t+'</span><span>Content is stored on '+esc(m.name)+' (asleep)</span></div>';
      var isTool=e.k==="c"&&/^(Ran |Read |Installing|Wants to run|Patched|Rendered|Asked)/.test(e.x);
      return '<div class="e '+e.k+'"><span class="t">'+e.t+'</span><span>'+(isTool?'<span class="tool">'+esc(e.x)+'</span>':esc(e.x))+'</span></div>'}).join("")||'<div class="muted">Nothing yet.</div>';
    var hubs=S.hub.filter(function(h){return h.tid===t.id});
    var run=(t.status==="working"||t.status==="needs_input")&&!t.stopped;
    var ctl=run?'<div class="row"><button class="btn sm" data-a="spause" data-v="'+t.id+'">'+(t.paused?"Resume":"Pause")+'</button><button class="btn sm bad" data-a="sstop" data-v="'+t.id+'">Stop</button><input id="steerin" type="text" placeholder="Tell the agent something" style="flex:1;min-width:160px;border:1px solid var(--line);background:var(--surface);border-radius:6px;padding:6px 10px" value="'+esc(S.steer)+'"><button class="btn sm primary" data-a="ssteer" data-v="'+t.id+'">Send</button></div>':"";
    body=ctl+'<div class="card"><h3>What the agent did</h3><div class="tl" style="margin-top:8px">'+tl+'</div></div>'+(hubs.length?'<div class="card"><h3>Questions it asked</h3><div class="tl" style="margin-top:8px">'+hubs.map(function(h){return '<div class="e"><span class="t"></span><span>'+esc(h.x)+'</span></div>'}).join("")+'</div></div>':"");
  }else if(S.ttab==="screen"){body=vScreen(t,m,asleep);
  }else if(S.ttab==="changes"){
    body=t.pushed?vPR(t)+vDiff(t)+vGraph():'<div class="note">No changes yet. They appear when the agent pushes a branch.</div>';
  }else if(S.ttab==="files"){
    body=t.arts.length?'<div class="card"><h3>Files</h3>'+t.arts.map(function(a){return '<div class="row" style="justify-content:space-between;font-size:13px"><span class="mono">'+esc(a.p)+'</span><span class="muted">'+a.s+'</span></div>'}).join("")+'<p class="muted" style="margin-top:6px;font-size:12px">Saved when the task finished. Read-only at .muster/files/'+t.id+'/</p></div>':'<div class="note">This task did not produce large files.</div>';
  }else{
    var ver=t.ver?st(t.ver.ok?"ready":"failed",t.ver.ok?"Passed":"Failed")+' '+esc(t.ver.x):'<span class="muted">Not run yet</span>';
    var mine=S.wire.filter(function(w){return w.x.indexOf(t.id)>=0}).slice(0,8);
    body='<div class="grid"><div class="card"><h3>What this task may do</h3><div class="kv" style="margin-top:6px"><span>Runs on</span><span>'+esc(m.name)+'</span><span>Needs labels</span><span class="mono">'+esc((t.needs||[]).join("  ")||"none")+'</span><span>Account</span><span>'+esc(lease(t))+'</span><span>Agent</span><span>'+esc(t.agent)+'</span><span>Changes only</span><span class="mono">'+esc(t.owned.join("  ")||"nothing")+'</span><span>Reads only</span><span class="mono">'+esc(t.ro.join("  "))+'</span><span>Done when</span><span class="mono">'+esc(t.accept)+'</span><span>Budget</span><span>'+esc(t.budget)+'</span><span>Cost so far</span><span>$'+t.cost.toFixed(2)+'</span><span>Work area</span><span class="mono">its own copy of the repo</span><span>Worker context</span><span>'+(m.context?esc(m.context.role)+': '+esc(m.context.text):'none')+'</span><span>Session context</span><span>'+(t.sctx?esc(t.sctx):'none, only the goal above')+'</span></div></div>'+
     '<div class="card"><h3>Check before it can say done</h3><p style="margin-top:6px">'+ver+'</p><p class="muted" style="font-size:12px;margin-top:6px">A task cannot finish until its check passes.</p></div></div>'+
     '<div class="card soft"><h3>Activity details</h3><div class="wire" style="margin-top:6px">'+(mine.length?mine.map(wrow).join(""):'<div class="muted">Nothing yet.</div>')+'</div></div>';
  }
  var ban="";
  if(t.stopped)ban='<div class="banner"><div><b>You stopped this task</b><p>The branch '+esc(t.branch)+' keeps what was done so far. Nothing was merged.</p></div><div class="row"><button class="btn sm primary" data-a="retry" data-v="'+t.id+'">Start it again</button></div></div>';
  else if(t.status==="failed")ban='<div class="banner bad"><div><b>This task failed</b><p>'+esc(t.failMsg||"The agent used its whole budget (150k tokens) before the check passed. The last run: 1 failed, 23 passed. Nothing was pushed.")+'</p></div><div class="row"><button class="btn sm primary" data-a="retry" data-v="'+t.id+'">Retry with a bigger budget</button><button class="btn sm" data-a="rerun" data-v="'+t.id+'">Run on another worker</button></div></div>';
  else if(t.paused)ban='<div class="banner"><div><b>Paused by you</b><p>The agent stops after its current step. Nothing is lost.</p></div><div class="row"><button class="btn sm primary" data-a="spause" data-v="'+t.id+'">Resume</button></div></div>';
  else if(t.status==="queued"&&t.blocked)ban='<div class="banner"><div><b>Waiting for '+esc(t.blocked)+'</b><p>This task needs '+esc(t.owned.join(", "))+', which '+esc(t.blocked)+' is changing. It starts by itself when that finishes.</p></div></div>';
  return '<div class="pad"><div class="row"><button class="btn sm ghost" data-a="back">&larr; All tasks</button></div>'+
    '<div class="row" style="justify-content:space-between;flex-wrap:nowrap"><h2 class="ell">'+esc(t.title)+'</h2>'+tpill(t)+'</div>'+ban+
    (asleep?'<div class="notice">This task\'s conversation is stored on <b>'+esc(m.name)+'</b>, which is asleep. You can see its state, not its content. It continues when the worker wakes.</div>':"")+
    '<div class="card soft"><div class="eyebrow">Goal (fixed)</div><p>'+esc(t.goal)+'</p><p class="muted" style="font-size:12px;margin-top:4px">'+esc(t.id)+' · on '+esc(m.name)+' · changes only '+esc(t.owned.join(", ")||"nothing")+'. A new request becomes a new task.</p></div>'+
    '<div class="stabs">'+tabs+'</div>'+body+'</div>';
}
function vScreen(t,m,asleep){
  if(asleep)return '<div class="notice">'+esc(m.name)+' is asleep. You can see this session\'s state, not its screen. It is shown again when the worker wakes.</div>';
  var ev=t.events.filter(function(e){return e.k==="c"}).slice(-9),ctl=S.ctl===t.id,cmd=t.agent==="Codex"?"codex":"claude";
  var lines=ev.map(function(e){return '<div class="o">'+esc(e.x)+'</div>'}).join("")||'<div class="o dim">Nothing on the screen yet.</div>';
  return '<div class="card"><div class="row" style="justify-content:space-between"><h3>Screen: '+esc(m.name)+' · ~/muster/'+esc(t.id)+'</h3>'+(ctl?'<span class="pill info">You are in control</span>':'<span class="pill">Viewing</span>')+'</div>'+
   '<div class="term" style="margin-top:8px"><div class="o" style="opacity:.6">$ '+cmd+'  (session '+esc(t.id)+', worktree on '+esc(t.branch)+')</div>'+lines+'<div class="pr"><span>&gt;</span>'+(ctl?'<input id="scrin" type="text" autocomplete="off" aria-label="Type to the session" placeholder="type to the agent">':'<span style="opacity:.6">read only</span>')+'</div></div>'+
   '<div class="row" style="margin-top:8px">'+(ctl?'<button class="btn sm" data-a="release">Release control</button>':'<button class="btn sm primary" data-a="take" data-v="'+t.id+'">Take control</button>')+'<span class="muted s">The same screen as the terminal tab on the worker. Typing from here needs Take control and is recorded.</span></div></div>';
}
function vPR(t){
  var merged=t.status==="merged";
  return '<div class="card"><div class="row" style="justify-content:space-between"><b>Pull request '+esc(t.pr)+' · '+esc(t.title)+'</b>'+st("ready",merged?"Merged":"Ready to review")+'</div><div class="muted" style="font-size:13px;margin:4px 0">Branch '+esc(t.branch)+' · tests passed (24) · opened by the agent on office-pc</div><div class="row">'+(merged?"":'<button class="btn good" data-a="merge">Merge pull request '+esc(t.pr)+'</button>')+'<button class="btn" data-a="ghopen">Open on GitHub</button></div></div>';
}
function vDiff(t){
  var out='<div class="card"><h3>Changed files</h3><p class="muted" style="font-size:12px;margin:4px 0 8px">Click a line number to leave a note for the agent. The diff comes from GitHub, so it stays readable when the worker sleeps.</p><div class="diff">';
  DIFF.forEach(function(d,i){
    if(d.f){out+='<div class="fh">'+esc(d.f)+'</div><div class="hh">'+esc(d.h)+'</div>';return}
    out+='<div class="ln '+d.t+'"><button data-a="cmt" data-v="'+i+'" aria-label="Comment on line '+d.n+'">'+d.n+'</button><span>'+esc(d.x)+'</span></div>';
    if(S.cmt===i)out+='<div style="padding:8px 10px;background:var(--surface2)"><input id="cmtin" type="text" placeholder="Note for the agent" style="width:100%;border:1px solid var(--line);background:var(--surface);border-radius:6px;padding:6px 8px"><div class="row" style="margin-top:6px"><button class="btn sm primary" data-a="cmtsend">Send to the agent</button><button class="btn sm" data-a="cmtx">Cancel</button></div></div>';
  });
  return out+'</div></div>';
}
function vGraph(){
  var t=T("t-101"),pushed=t&&t.pushed,merged=t&&t.status==="merged";
  var base=["Initial import","Add invoice export","Fix cart rounding","Add export tests","Update CI"];
  var x0=50,dx=80,ym=40,yb=100,svg="";
  svg+='<line class="gline" x1="'+x0+'" y1="'+ym+'" x2="'+(x0+dx*4)+'" y2="'+ym+'"/>';
  base.forEach(function(m,i){svg+='<circle class="gdot" cx="'+(x0+dx*i)+'" cy="'+ym+'" r="6"/><text class="gtxt m" x="'+(x0+dx*i)+'" y="'+(ym-14)+'" text-anchor="middle">'+esc(m)+'</text>'});
  var last=x0+dx*4;
  if(pushed){
    svg+='<path class="gline br" d="M'+last+' '+ym+' C'+(last+30)+' '+ym+' '+(last+20)+' '+yb+' '+(last+60)+' '+yb+'"/><line class="gline br" x1="'+(last+60)+'" y1="'+yb+'" x2="'+(last+140)+'" y2="'+yb+'"/>';
    svg+='<circle class="gdot br" cx="'+(last+60)+'" cy="'+yb+'" r="6"/><circle class="gdot br" cx="'+(last+140)+'" cy="'+yb+'" r="6"/><text class="gtxt" x="'+(last+60)+'" y="'+(yb+22)+'" text-anchor="middle">Format dates in UTC</text><text class="gtxt" x="'+(last+140)+'" y="'+(yb+22)+'" text-anchor="middle">Add regression test</text><text class="gtxt m" x="'+(last+100)+'" y="'+(yb+38)+'" text-anchor="middle">muster/t-101-invoice-export</text>';
    if(merged){svg+='<line class="gline" x1="'+last+'" y1="'+ym+'" x2="'+(last+170)+'" y2="'+ym+'"/><path class="gline br" d="M'+(last+140)+' '+yb+' C'+(last+160)+' '+yb+' '+(last+150)+' '+ym+' '+(last+170)+' '+ym+'"/><circle class="gdot" cx="'+(last+170)+'" cy="'+ym+'" r="6"/><text class="gtxt" x="'+(last+170)+'" y="'+(ym-14)+'" text-anchor="middle">Merge #128</text>'}
  }
  return '<div class="card"><h3>History</h3><div class="gbox" style="margin-top:6px"><svg viewBox="0 0 560 150" role="img" aria-label="Commit history: the task branch leaves main and merges back">'+svg+'</svg></div><p class="muted" style="font-size:12px;margin-top:6px">Agents never push to main. Each task works on its own branch, and the result comes back as a pull request.</p></div>';
}
function timeline(){
  var ms=S.machines.slice(0,3),lh=30,H=40+ms.length*lh,svg="";
  var ticks=["6 am","9 am","12","3 pm","6 pm","9 pm","now"];
  ticks.forEach(function(t,i){var x=90+i*76;svg+='<line x1="'+x+'" y1="22" x2="'+x+'" y2="'+(H-6)+'" stroke="var(--line)"/><text class="gtxt m" x="'+x+'" y="14" text-anchor="middle">'+t+'</text>'});
  var example={mac:[[0.06,0.2,"ready"],[0.34,0.42,"ready"]],win:[[0.38,0.52,"ready"]],srv:[[0.02,0.98,"ready"]]};
  ms.forEach(function(m,i){
    var y=30+i*lh;svg+='<text class="gtxt" x="4" y="'+(y+15)+'">'+esc(m.name)+'</text>';
    (example[m.id]||[]).forEach(function(b){svg+='<rect x="'+(90+b[0]*456)+'" y="'+(y+4)+'" width="'+((b[1]-b[0])*456)+'" height="16" rx="3" fill="var(--accent)" opacity=".35"/>'});
    S.tasks.filter(function(t){return t.mid===m.id}).forEach(function(t,j){var s=tstate(t)[0];var col={need:"var(--warn)",failed:"var(--bad)",ready:"var(--good)",working:"var(--accent)",asleep:"var(--muted)",offline:"var(--muted)"}[s];
      svg+='<rect x="'+(90+0.86*456-j*10)+'" y="'+(y+4)+'" width="'+(0.12*456)+'" height="16" rx="3" fill="'+col+'"/>'+(s==="need"?'<text x="'+(90+0.98*456)+'" y="'+(y+17)+'" fill="#fff" font-size="12" text-anchor="end" font-weight="700">!</text>':"")});
    if(m.status==="sleeping")svg+='<rect x="'+(90+0.9*456)+'" y="'+(y+4)+'" width="'+(0.1*456)+'" height="16" rx="3" fill="none" stroke="var(--muted)" stroke-dasharray="3 3"/><text class="gtxt m" x="'+(90+0.95*456)+'" y="'+(y+16)+'" text-anchor="middle">asleep</text>';
  });
  return '<div class="gbox"><svg viewBox="0 0 560 '+H+'" role="img" aria-label="Last 24 hours: when each worker ran tasks">'+svg+'</svg></div><p class="muted" style="font-size:12px;margin-top:4px">Example history. Bars are tasks, grouped by worker. A dashed box means the worker was asleep.</p>';
}
function vMachines(){
  if(S.wiz)return vWizard();
  if(S.msel&&M(S.msel))return vMachine(M(S.msel));
  var cards=S.machines.length?S.machines.map(function(m){
    var mine=S.tasks.filter(function(t){return t.mid===m.id&&(t.status==="working"||t.status==="needs_input"||t.status==="in_review")});
    var chips=mine.length?mine.map(function(t){return '<span class="chipt">'+tpill(t)+' <span class="mono">'+esc(t.id)+'</span></span>'}).join(""):'<span class="muted" style="font-size:13px">No tasks</span>';
    var sub=m.status==="sleeping"?'Last seen '+esc(m.seen)+(mine.length?' · '+mine.length+' task'+(mine.length===1?"":"s")+' paused, will resume':""):connText(m);
    return '<div class="card"><div class="row" style="justify-content:space-between"><h3>'+esc(m.name)+'</h3>'+mpill(m)+'</div>'+
     '<div class="muted" style="font-size:13px">'+esc(m.kind)+' · '+esc(m.where)+' · '+esc(m.os)+'</div><div class="row" style="gap:4px;margin-top:4px">'+(m.labels||[]).map(function(l){return '<span class="pill">'+esc(l)+'</span>'}).join("")+'</div>'+
     '<div class="row" style="margin:8px 0">'+st(m.strong?"ready":"need",m.sandbox)+(S.host===m.id?'<span class="pill info">Chat runs here</span>':"")+'<span class="pill">Busy '+run(m)+' of '+m.slots+'</span></div>'+
     '<div class="row" style="margin-bottom:6px">'+chips+'</div>'+
     '<div class="mm" style="margin:6px 0"><span>CPU</span><div class="bar"><div style="width:'+load(m).cpu+'%"></div></div><span>'+load(m).cpu+'%</span><span>Memory</span><div class="bar"><div style="width:'+load(m).mem+'%"></div></div><span>'+load(m).mem+'%</span></div>'+
     '<div class="muted" style="font-size:12px">'+m.agents.map(function(a){return esc(a[0])+' '+esc(a[1].toLowerCase())}).join(" · ")+'</div><div class="muted" style="font-size:12px">'+(m.status==="sleeping"?"":"Heartbeat 4 s ago · ")+sub+'</div>'+
     '<div class="row" style="margin-top:8px"><button class="btn sm" data-a="mopen" data-v="'+m.id+'">Open</button><button class="btn sm demo-only" data-a="lid" data-v="'+m.id+'">'+(m.status==="sleeping"?"Demo: open the lid":"Demo: close the lid")+'</button></div></div>'}).join(""):
    '<div class="empty"><p><b>No workers yet.</b></p><p>Connect your first computer. It connects out to this website, so nothing is opened on your network.</p></div>';
  var sl=S.machines.filter(function(m){return m.status==="sleeping"}).length;
  return '<div class="pad"><div class="row" style="justify-content:space-between"><h2>Workers</h2><button class="btn primary" data-a="addm">Add a worker</button></div>'+
   '<div class="muted">'+S.machines.length+' worker'+(S.machines.length===1?"":"s")+(sl?' · '+sl+' asleep':"")+'. Asleep is fine: tasks wait and continue when the worker wakes.</div>'+
   '<div class="grid">'+cards+'</div>'+(S.machines.length?'<div class="card"><h3>Last 24 hours</h3>'+timeline()+'</div>':"")+'</div>';
}
function vWizard(){
  var w=S.wiz,tp=w.tp,ph=w.phase;
  var stepNo={waiting:1,installing:1,confirm:2,checks:3,done:4,firewall:1,expired:1}[ph];
  var steps=["1 Run the command","2 Confirm the code","3 Setup check","4 Done"].map(function(x,i){return '<span class="'+((i+1<stepNo)?"done":((i+1===stepNo)?"on":""))+'">'+x+'</span>'}).join("");
  var pick=["macos","windows","linux"].map(function(o){return '<button class="chip" data-a="wos" data-v="'+o+'" aria-pressed="'+(w.os===o)+'" '+(ph==="waiting"?"":"disabled")+'>'+({macos:"Mac",windows:"Windows",linux:"Linux"})[o]+'</button>'}).join("");
  var winOpts=w.os==="windows"?'<div class="card soft"><b>How should Windows run agents?</b><label class="tog"><input type="radio" name="wm" data-wm="wsl" '+(w.wmode==="wsl"?"checked":"")+(ph==="waiting"?"":" disabled")+'><span><b>Safer (recommended)</b><br><span class="muted" style="font-size:12px">Installs inside WSL2, so agents run in a sandbox. Needs administrator rights and one restart.</span></span></label><label class="tog"><input type="radio" name="wm" data-wm="native" '+(w.wmode==="native"?"checked":"")+(ph==="waiting"?"":" disabled")+'><span><b>Quick</b><br><span class="muted" style="font-size:12px">Installs for your user only. No admin, no restart. Agents run without a sandbox.</span></span></label></div>':"";
  var body;
  if(ph==="waiting"||ph==="installing"){
    body='<div class="card"><div class="ospick row">'+pick+'<span class="muted" style="font-size:12px">We think this computer is a '+({macos:"Mac",windows:"Windows PC",linux:"Linux worker"})[w.os]+'.</span></div>'+winOpts+
     '<div class="card soft"><b>Where should this worker run?</b><div class="row" style="margin-top:6px"><button class="chip" data-a="wscope" data-v="computer" aria-pressed="'+(w.scope!=="folder")+'">The whole computer (background service)</button><button class="chip" data-a="wscope" data-v="folder" aria-pressed="'+(w.scope==="folder")+'">One folder (this terminal tab)</button></div><p class="muted s" style="margin-top:6px">'+(w.scope==="folder"?"The worker runs in the terminal tab you paste into, for one folder, until you close the tab. Open one tab per worker.":"Installed as a service. It starts with the computer and can run many sessions, Claude and Codex together.")+'</p><b style="display:block;margin-top:8px">Where do its agents sign in?</b><div class="row" style="margin-top:6px"><button class="chip" data-a="wlogin" data-v="broker" aria-pressed="'+(w.login!=="own")+'">From the website (default)</button><button class="chip" data-a="wlogin" data-v="own" aria-pressed="'+(w.login==="own")+'">Use the login already on this worker</button></div></div>'+
     '<h3 style="margin-top:10px">Waiting for your computer</h3><p class="muted">Paste this into '+({macos:"Terminal",windows:"PowerShell",linux:"a terminal"})[w.os]+' on the computer you want to add.</p><div class="code" style="margin-top:6px">'+esc(wizCmd(w))+'</div>'+
     '<p class="muted" style="font-size:13px;margin-top:6px">This code works for 10 minutes: <b>'+CODE+'</b>. Nothing has been installed yet. Your computer connects out to us, so we never open a port into it.</p>'+
     '<div class="row" style="margin-top:8px"><button class="btn primary demo-only" data-a="wizrun" '+(ph==="waiting"?"":"disabled")+'>Demo: run it on the computer</button><button class="btn demo-only" data-a="wizfail" data-v="firewall" '+(ph==="waiting"?"":"disabled")+'>Demo: blocked by a firewall</button><button class="btn demo-only" data-a="wizfail" data-v="expired" '+(ph==="waiting"?"":"disabled")+'>Demo: code expired</button><button class="btn" data-a="wizcancel">Cancel</button></div></div>';
  }else if(ph==="confirm"){
    body='<div class="card"><h3>Your computer found us</h3><p>Confirm the code in your terminal says <b>'+CODE+'</b>.</p><div class="row" style="margin-top:8px"><button class="btn primary" data-a="wizyes">Yes, same code</button><button class="btn bad" data-a="wizcancel">No, cancel</button></div><p class="muted" style="font-size:12px;margin-top:6px">If the codes differ, someone else may be pairing. Choose No and nothing is added.</p></div>';
  }else if(ph==="checks"){
    body='<div class="card"><h3>Checking '+esc(tp.name)+'</h3><p class="muted">This takes a few seconds.</p></div>';
  }else if(ph==="done"){
    body='<div class="card"><h3>'+esc(tp.name)+' is paired and trusted</h3><div class="kv w" style="margin-top:6px"><span>System</span><span>'+esc(tp.os)+'</span><span>Protection</span><span>'+esc(tp.sandbox)+'</span><span>Busy</span><span>0 of '+tp.slots+' tasks</span></div>'+(tp.strong?"":'<div class="notice" style="margin-top:8px">Agents on this worker run without a sandbox. They can read anything your user can. You can switch to the safer option later.</div>')+
     '<p style="margin-top:10px"><b>Keep this computer available after a restart?</b></p><div class="row"><button class="btn sm" data-a="wizkeep" data-v="yes">Yes</button><button class="btn sm" data-a="wizkeep" data-v="no">Only when I run it</button></div><div class="row" style="margin-top:10px"><button class="btn primary" data-a="wizfinish">Continue</button></div></div>';
  }else if(ph==="firewall"){
    body='<div class="card"><h3>Can\'t reach us from this computer</h3><p>The installer could not connect to muster.example on port 443. This is usually a company firewall or a VPN blocking it.</p><p style="margin-top:6px"><b>Fix:</b> allow outbound HTTPS to muster.example, or turn off the VPN and try again.</p><p class="muted" style="margin-top:6px">Your files are untouched. Nothing was added.</p><div class="row" style="margin-top:8px"><button class="btn primary" data-a="wizretry">Run the check again</button><button class="btn" data-a="wizcopy">Copy details for IT</button></div></div>';
  }else{
    body='<div class="card"><h3>This code has expired</h3><p>Codes work for 10 minutes and only once. Nothing was installed.</p><div class="row" style="margin-top:8px"><button class="btn primary" data-a="wizretry">Get a new code</button></div></div>';
  }
  return '<div class="pad"><h2>Add a worker</h2><div class="wsteps">'+steps+'</div>'+body+'<div class="note">The right-hand side shows what happens on the computer itself. This page is the source of truth for status.</div></div>';
}
function wrow(w){return '<div class="w"><span class="t">'+w.t+'</span><span class="p">'+esc(nname(w.a))+' → '+esc(nname(w.b))+'</span><span class="k"><span class="pill '+(w.kind==="meta"?"good":(w.kind==="direct"?"info":"warn"))+'">'+(w.kind==="meta"?"kept":(w.kind==="direct"?"direct":"passes through"))+'</span></span><span>'+esc(w.x)+'</span></div>'}
function vMachine(m){
  var tabs=[["overview","Overview"],["remote","Remote access"],["activity","Activity"],["settings","Settings"]].map(function(x){return '<button class="chip" data-a="mtab" data-v="'+x[0]+'" aria-pressed="'+(S.mtab===x[0])+'">'+x[1]+'</button>'}).join("");
  var body="",l=load(m);
  if(S.mtab==="overview"){
    var ts=S.tasks.filter(function(t){return t.mid===m.id});
    body='<div class="grid"><div class="card"><h3>Status</h3><div class="kv w" style="margin-top:6px"><span>State</span><span>'+mpill(m)+'</span><span>Connection</span><span>'+(m.status==="sleeping"?"Last seen "+esc(m.seen):connText(m))+'</span><span>Where</span><span>'+esc(m.where)+' · '+esc(m.os)+'</span><span>Protection</span><span>'+esc(m.sandbox)+'</span><span>Load</span><span>'+(l.cpu>80?"Busy: "+l.cpu+"% CPU":"Light")+'</span></div></div>'+
     '<div class="card"><h3>Agents and accounts on this worker</h3>'+m.agents.map(function(a){return '<div class="srow"><span><b>'+esc(a[0])+'</b> · '+esc(a[1])+'</span><span class="muted">'+esc(a[2])+'</span></div>'}).join("")+'<p class="muted" style="font-size:12px;margin-top:6px">No login is stored on this worker. Each task borrows a session from the website vault and returns it when done.</p></div></div>'+
     '<div class="card"><h3>Context</h3>'+(m.context?'<div class="kv w" style="margin-top:6px"><span>Role</span><span>'+esc(m.context.role)+'</span><span>What it is for</span><span>'+esc(m.context.text||"(from the file only)")+'</span><span>File on the worker</span><span class="mono">'+(m.context.file?esc(m.context.file):'none')+'</span></div><p class="muted s" style="margin-top:6px">Every new session starts with this, then adds its own. Running sessions keep what they started with.</p>':'<div class="muted s">No context. Sessions on this worker start with only their task.</div>')+'<div class="row" style="margin-top:8px"><button class="btn sm" data-a="mtab" data-v="settings">'+(m.context?"Edit context":"Add context")+'</button></div></div>'+
     '<div class="card"><h3>Tasks on this worker</h3>'+(ts.length?ts.map(function(t){return '<button class="srow" data-a="open" data-v="'+t.id+'" style="text-align:left;width:100%;background:none;border:0;border-bottom:1px solid var(--line)"><span>'+esc(t.id)+' · '+esc(t.title)+'</span>'+tpill(t)+'</button>'}).join(""):'<div class="muted">No tasks right now.</div>')+'</div>';
  }else if(S.mtab==="remote"){
    var sub='<div class="stabs"><button class="chip" data-a="rsub" data-v="terminal" aria-pressed="'+(S.rsub==="terminal")+'">Terminal</button><button class="chip" data-a="rsub" data-v="files" aria-pressed="'+(S.rsub==="files")+'">Files and ports</button></div>';
    if(!m.termAllowed)body='<div class="notice"><b>Remote access is off on '+esc(m.name)+'.</b><p style="margin-top:4px">Turning it on gives you a shell on this computer from the browser. It skips the agent sandbox, so it asks you to sign in again with your passkey. Someone at the computer can also turn it on from the app.</p><div class="row" style="margin-top:8px"><button class="btn sm primary" data-a="enterm" data-v="'+m.id+'">Turn on (asks for passkey)</button></div></div>';
    else if(m.status==="sleeping")body='<div class="notice">The worker is asleep, so remote access is unavailable.</div>';
    else if(S.rsub==="terminal"){var log=S.tlog[m.id]||(S.tlog[m.id]=["Connected to "+m.name+". Type help for the commands this prototype knows."]);
      body=sub+'<div class="card"><div class="row" style="justify-content:space-between"><h3>Terminal · '+esc(m.name)+'</h3><span class="pill warn">Recorded · expires in 15 min</span></div><div class="term" style="margin-top:8px">'+log.map(function(x){return '<div class="o">'+esc(x)+'</div>'}).join("")+'<div class="pr"><span>$</span><input id="tin" type="text" autocomplete="off" aria-label="Terminal command" placeholder="try: help"></div></div></div>'}
    else body=sub+'<div class="grid"><div class="card"><h3>Files (task work area, read only)</h3><div class="code" style="margin-top:6px">'+esc(TREE.join("\n"))+'</div></div><div class="card"><h3>Ports</h3><div class="srow"><span class="mono">3000 · dev server</span><button class="btn sm" data-a="portopen">Open through the website</button></div><p class="muted" style="font-size:12px;margin-top:6px">The page opens on a separate address that expires. The port is never exposed on the network.</p></div></div>';
  }else if(S.mtab==="activity"){
    var mine=S.wire.filter(function(w){return w.a===nid(m.id)||w.b===nid(m.id)}).slice(0,14);
    body='<div class="card"><h3>Activity details for '+esc(m.name)+'</h3><div class="wire" style="margin-top:6px">'+(mine.length?mine.map(wrow).join(""):'<div class="muted">Nothing yet.</div>')+'</div></div>';
  }else body='<div class="card"><h3>Context for this worker</h3><p class="muted s" style="margin:4px 0 8px">Optional. Say what this worker is for. Use the website text, a file kept on the worker, or both: they are joined, website first. The file is read each time a session starts. Only new sessions get a change. Leave everything empty for a general worker.</p><label class="s muted">Role</label><input id="ctxrole" type="text" value="'+esc(m.context?m.context.role:"")+'" placeholder="for example reviewer" style="width:100%;margin:2px 0 8px"><label class="s muted">File on the worker (optional)</label><input id="ctxfile" type="text" value="'+esc(m.context&&m.context.file?m.context.file:"")+'" placeholder=".muster/context.md" style="width:100%;margin:2px 0 8px"><label class="s muted">What it is for (set here on the website)</label><textarea id="ctxtext" rows="3" style="width:100%;height:auto;padding:8px 10px;margin:2px 0 8px" placeholder="What this worker does, what it must not do">'+esc(m.context?m.context.text:"")+'</textarea><div class="row"><button class="btn sm primary" data-a="ctxsave" data-v="'+m.id+'">Save context</button>'+(m.context?'<button class="btn sm" data-a="ctxclear" data-v="'+m.id+'">Remove context</button>':"")+'</div></div><div class="card"><h3>Settings</h3><div class="kv w" style="margin-top:6px"><span>Name</span><span>'+esc(m.name)+'</span><span>Tasks at once</span><span>'+m.slots+'</span><span>Stay awake during tasks</span><span>'+(m.awake?"Yes":"No")+'</span><span>Start at login</span><span>'+(m.login?"Yes":"No")+'</span><span>Runs as</span><span>'+(m.scope==="folder"?"one folder (terminal tab)":"the whole computer")+'</span><span>Agent login</span><span>'+(m.agentLogin==="own"?"this worker's own login":"from the website (default)")+'</span></div><div class="row" style="margin-top:8px"><button class="btn sm" data-a="loginsrc" data-v="'+m.id+'">Switch agent login</button></div><div class="row" style="margin-top:10px"><button class="btn sm" data-a="setchat" data-v="'+m.id+'">Run the chat here</button><button class="btn sm bad" data-a="removew" data-v="'+m.id+'">Remove this worker</button></div></div>';
  return '<div class="pad"><div class="row"><button class="btn sm" data-a="mback">All workers</button></div><div class="row" style="justify-content:space-between"><h2>'+esc(m.name)+'</h2>'+mpill(m)+'</div><div class="stabs">'+tabs+'</div>'+body+'</div>';
}
function diagram(){
  var N={browser:[60,40],phone:[60,125],broker:[290,85],git:[520,35],bucket:[520,100]};
  var ws=S.machines.slice(0,3);var wx=[130,290,450];
  ws.forEach(function(m,i){N[nid(m.id)]=[wx[i],200]});
  var E=[["browser","broker"],["phone","broker"],["broker","git"]];
  ws.forEach(function(m){E.push([nid(m.id),"broker"]);E.push([nid(m.id),"git","dir"]);E.push([nid(m.id),"bucket","dir"])});
  var h="";
  E.forEach(function(e){var a=N[e[0]],b=N[e[1]];var on=(S.lit[ek(e[0],e[1])]||0)>0;h+='<line class="pedge'+(e[2]?" dir":"")+(on?" on":"")+'" x1="'+a[0]+'" y1="'+a[1]+'" x2="'+b[0]+'" y2="'+b[1]+'"/>'});
  function node(id,t,s,cls,w){var p=N[id];w=w||96;return '<g class="pnode '+(cls||"")+'"><rect x="'+(p[0]-w/2)+'" y="'+(p[1]-19)+'" width="'+w+'" height="38" rx="8"/><text x="'+p[0]+'" y="'+(p[1]-2)+'" text-anchor="middle">'+esc(t)+'</text><text class="sub" x="'+p[0]+'" y="'+(p[1]+12)+'" text-anchor="middle">'+esc(s)+'</text></g>'}
  h+=node("browser","Your browser","you","")+node("phone","Your phone","approvals","")+node("broker","This website","keeps state","hub",110)+node("git","GitHub","your repository","")+node("bucket","Your storage","large files","");
  ws.forEach(function(m){h+=node(nid(m.id),m.name,m.status,m.status==="sleeping"?"off":"",110)});
  return '<div class="diagbox"><svg viewBox="0 0 600 240" role="img" aria-label="How your browser, phone, workers, GitHub and storage connect through this website">'+h+'</svg></div>';
}
function setConnections(){
  function row(p,label){var a=S.acc[p];var n=S.tasks.filter(function(t){return lease(t).indexOf(label)===0&&(t.status==="working"||t.status==="needs_input")}).length;
    return '<div class="srow" style="align-items:center"><span><b>'+label+'</b>'+(a?' <span class="pill good">Connected</span>':' <span class="pill">Not connected</span>')+'<br><span class="muted s">'+(a?esc(a.email)+' · '+esc(a.plan)+' plan · session refreshed 2 min ago · '+n+' lease'+(n===1?"":"s")+' now':'Sign in to run '+(p==="claude"?"Claude Code":"Codex")+' on your workers')+'</span></span><span class="row">'+(a?'<button class="btn sm" data-a="connect" data-v="'+p+'">Reconnect</button><button class="btn sm bad" data-a="disc" data-v="'+p+'">Disconnect</button>':'<button class="btn sm primary" data-a="connect" data-v="'+p+'">Sign in</button>')+'</span></div>'}
  var L=leases();
  return '<div class="card"><h3>Accounts</h3><div class="srow" style="align-items:center"><span><b>GitHub</b> <span class="pill good">Connected</span><br><span class="muted s">Signed in as @you · App on acme/shop-app only · token per task, valid 1 hour · no SSH key · cannot see other repositories</span></span><span class="row"><button class="btn sm bad" data-a="nope2">Disconnect</button></span></div>'+row("claude","Claude")+row("codex","Codex")+'</div>'+
   '<div class="card"><h3>Vault</h3><p class="muted s" style="margin:4px 0 8px">Sessions and the GitHub App key are encrypted. A worker gets a short lease for one task, kept in memory and revoked when the task ends or the worker is removed.</p><div class="kv w"><span>Encryption</span><span>Per-account key, wrapped by a master key</span><span>Lease length</span><span>15 minutes, renewed while the task runs</span><span>Last refresh</span><span>Claude 2 min ago · Codex 9 min ago</span></div></div>'+
   '<div class="card"><h3>Leases right now</h3>'+(L.length?'<div style="overflow-x:auto"><table style="border-collapse:collapse;width:100%;min-width:420px"><thead><tr><th style="text-align:left;padding:6px 8px">Task</th><th style="text-align:left;padding:6px 8px">Worker</th><th style="text-align:left;padding:6px 8px">Account</th><th style="text-align:left;padding:6px 8px">Expires</th></tr></thead><tbody>'+L.map(function(t,i){return '<tr><td class="mono" style="padding:6px 8px;border-top:1px solid var(--line)">'+esc(t.id)+'</td><td style="padding:6px 8px;border-top:1px solid var(--line)">'+esc(M(t.mid).name)+'</td><td style="padding:6px 8px;border-top:1px solid var(--line)">'+esc(lease(t))+'</td><td class="mono" style="padding:6px 8px;border-top:1px solid var(--line)">'+(12-i*3)+' min</td></tr>'}).join("")+'</tbody></table></div>':'<div class="muted s">No worker holds a lease. Nothing is stored on your workers.</div>')+'</div>'}
function setPolicy(){
  var P=S.pol;function tg(k,txt,sub){return '<label class="tog"><input type="checkbox" data-pol="'+k+'" '+(P[k]?"checked":"")+'><span><b>'+txt+'</b>'+(sub?'<br><span class="muted s">'+sub+'</span>':"")+'</span></label>'}
  return '<div class="card"><h3>Agents talking to each other</h3><p class="muted s" style="margin:4px 0 8px">One worker can ask another to do something. Every call goes through this website, which checks it here and records it.</p><div class="row"><button class="chip" data-a="polpeer" data-v="closed" aria-pressed="'+(P.peer==="closed")+'">Only when allowed</button><button class="chip" data-a="polpeer" data-v="open" aria-pressed="'+(P.peer==="open")+'">Open between my workers</button></div></div>'+
   '<div class="card"><h3>What a call may do</h3>'+tg("ro","Calls are read-only by default","Writing needs the actions below or your approval")+tg("tests","Run tests and builds","Allowed without asking")+tg("db","Query the production database, read-only","workers labelled prod-db")+tg("approve","Ask me before writing in a labelled zone","for example prod-db or vpn:corp")+'</div>'+
   '<div class="card"><h3>Remote terminal</h3>'+tg("pk","Ask for a passkey to open a terminal on a worker","Always on for workers labelled prod-db")+tg("second","Ask a second person to approve","Not needed for personal use")+'</div>'}
function setStorage(){
  var n=0;S.tasks.forEach(function(t){n+=t.arts.length});
  return '<div class="card"><h3>Large files</h3><p class="muted s" style="margin:4px 0 8px">Large files never go into Git. They are saved here by content, once, and a task links to them.</p><div class="kv w"><span>Where</span><span>Your own storage bucket</span><span>Used</span><span>'+(n?"92 MB of 20 GB":"0 MB of 20 GB")+'</span><span>Files</span><span>'+n+'</span></div></div>'+
   '<div class="card"><h3>How long to keep files</h3><div class="row" style="margin-top:6px">'+[["30","30 days"],["90","90 days"],["forever","Forever"]].map(function(x){return '<button class="chip" data-a="keep" data-v="'+x[0]+'" aria-pressed="'+(S.store.keep===x[0])+'">'+x[1]+'</button>'}).join("")+'</div><p class="muted s" style="margin-top:8px">Files linked from a merged pull request are kept as long as the pull request exists.</p></div>'}
function setAudit(){
  var F=[["all","Everything"],["task","Tasks"],["agents","Agent messages"],["vault","Accounts"],["term","Terminal"]];
  function ok(w){var x=w.x.toLowerCase();return S.audf==="all"||(S.audf==="task"&&/task|branch|pull request|merge|push/.test(x))||(S.audf==="agents"&&/question|answer|chat agent/.test(x))||(S.audf==="vault"&&/vault|lease|login|passkey|token|connected/.test(x))||(S.audf==="term"&&/terminal|remote access/.test(x))}
  var rows=S.wire.filter(ok).slice(0,30);
  return '<div class="card"><div class="row" style="justify-content:space-between"><h3>Audit log</h3><div class="stabs">'+F.map(function(f){return '<button class="chip" data-a="audf" data-v="'+f[0]+'" aria-pressed="'+(S.audf===f[0])+'">'+f[1]+'</button>'}).join("")+'</div></div><p class="muted s" style="margin:4px 0 8px">Every task, agent message, account lease and terminal session. Append-only. Content that passes through is not stored, only the fact that it happened.</p>'+
   (rows.length?'<div class="wire">'+rows.map(wrow).join("")+'</div>':'<div class="muted s">Nothing yet.</div>')+'</div>'}
function setAccount(){
  var opts=S.machines.map(function(m){return '<option value="'+m.id+'"'+(S.host===m.id?" selected":"")+'>'+esc(m.name)+(m.always?" (stays on)":"")+'</option>'}).join("");
  return '<div class="card"><div class="kv w"><span>Email</span><span>you@example.com</span><span>Sign-in</span><span>GitHub (@you)</span><span>Plan</span><span>Personal</span></div></div>'+
   '<div class="card"><h3>Where the communicator runs</h3><p class="muted s" style="margin:4px 0 8px">You chat with the communicator, a communicator worker. It is a worker like the others, not the website. It runs on one of your workers or on the built-in worker next to this website, and it talks to the sessions on your other workers. Pick one that stays on.</p>'+(S.machines.length?'<select id="hostsel" aria-label="Communicator worker">'+opts+'<option value="site"'+(S.host==="site"?" selected":"")+'>built-in worker (next to this website, always on)</option></select>':'<div class="note">Add a worker first.</div>')+'</div>'+
   '<div class="card"><h3>Where your content lives</h3><p style="margin-top:6px"><span class="pill good">Stays on your workers</span></p><p class="muted s" style="margin-top:6px">This website keeps state, timing, worker names, and your encrypted account vault. Conversations and code changes stream to your browser while a worker is awake. This website is not an AI model.</p></div>'+
   '<div class="card"><h3>Notifications</h3><label class="tog"><input type="checkbox" data-n="push" '+(S.notif.push?"checked":"")+'><span>Push to my phone when something needs me</span></label><label class="tog"><input type="checkbox" data-n="offline" '+(S.notif.offline?"checked":"")+'><span>Tell me when a worker goes offline</span></label><label class="tog"><input type="checkbox" data-n="digest" '+(S.notif.digest?"checked":"")+'><span>Send one digest instead of separate pushes</span></label></div>'+
   '<div class="card"><h3>Passkey for sensitive actions</h3><p class="muted s" style="margin:4px 0 8px">GitHub signs you in. A passkey confirms approvals, remote terminal and adding a worker.</p><div class="srow"><span>This laptop</span><span class="muted">added today</span></div><div class="srow"><span>Phone</span><span class="muted">added today</span></div><div class="row" style="margin-top:10px"><button class="btn sm bad" data-a="nope2">Sign out everywhere</button></div></div>'}
function vSettings(){
  var tabs=[["connections","Connections"],["policy","Policy"],["storage","Storage"],["audit","Audit log"],["account","Account"],["advanced","Advanced"]].map(function(x){return '<button class="chip" data-a="stab" data-v="'+x[0]+'" aria-pressed="'+(S.stab===x[0])+'">'+x[1]+'</button>'}).join("");
  var b="";
  if(S.stab==="connections")b=setConnections();
  else if(S.stab==="policy")b=setPolicy();
  else if(S.stab==="storage")b=setStorage();
  else if(S.stab==="audit")b=setAudit();
  else if(S.stab==="account")b=setAccount();
  else{
    var shown=S.wire.filter(function(w){return S.wf==="all"||w.kind==="meta"}).slice(0,12);
    b='<div class="note">Advanced is for debugging and for people who want to see how the pieces talk. You never need it day to day.</div>'+
     '<div class="card"><h3>Show both sides</h3><p class="muted" style="font-size:13px;margin:4px 0 8px">Shows the app on your worker next to this website, like the prototype does during setup.</p><div class="row"><button class="chip" data-a="mode" data-v="broker" aria-pressed="'+(S.mode==="broker")+'">Website only</button><button class="chip" data-a="mode" data-v="both" aria-pressed="'+(S.mode==="both")+'">Both sides</button></div></div>'+
     '<div class="card"><h3>How it connects</h3><div style="margin:8px 0">'+diagram()+'</div><p class="muted" style="font-size:12px">Solid lines go through this website. Dotted lines are direct: pushes to GitHub and large files skip the website. A lit line shows what just happened.</p></div>'+
     '<div class="card"><div class="row" style="justify-content:space-between"><h3>Activity details</h3><div class="row"><button class="chip" data-a="wf" data-v="all" aria-pressed="'+(S.wf==="all")+'">Everything</button><button class="chip" data-a="wf" data-v="meta" aria-pressed="'+(S.wf==="meta")+'">What this website keeps</button></div></div><p class="muted" style="font-size:12px;margin:4px 0 8px"><b>Kept</b> means state and timing, which this website stores. <b>Passes through</b> means content that is relayed live and not stored. <b>Direct</b> skips the website.</p><div class="wire">'+(shown.length?shown.map(wrow).join(""):'<div class="muted">Nothing yet.</div>')+'</div></div>';
  }
  return '<div class="pad"><h2>Settings</h2><div class="stabs">'+tabs+'</div>'+b+'</div>';
}
function vApp(){
  var map={home:vHome,chat:vChat,tasks:vTasks,machines:vMachines,settings:vSettings};
  return '<div class="shell">'+sideNav()+'<div class="main" id="main">'+repoBar()+map[S.view]()+'</div></div>';
}
function paneBroker(){
  var body=S.stage==="landing"?vLanding():(S.stage==="repo"?vRepo():vApp());
  var hd=window.__MAC?'<div class="pane-h chrome"><span class="dots"><i></i><i></i><i></i></span><span class="ctab"><i class="fav"></i><span class="ell">Muster · '+esc(({home:"Home",machines:"Workers",settings:"Settings"})[S.view]||"Muster")+'</span><b class="x">&times;</b></span><span class="plus">+</span><span class="grow"></span></div><div class="ctool"><span class="cnav" aria-hidden="true">&#8249;&nbsp;&nbsp;&#8250;&nbsp;&nbsp;&#8635;</span><span class="addr"><span class="lock">&#9679;</span> muster.example/'+esc(route())+'</span><span class="sid">'+sid()+'</span></div>':'<div class="pane-h"><span class="dots"><i></i><i></i><i></i></span><b>Website</b><span class="pill">'+sid()+'</span><span class="mono muted">muster.example/'+esc(route())+'</span></div>';
  var sb="";
  if(S.stage==="app"){var on=S.machines.filter(function(m){return m.status==="online"}).length,wk=S.tasks.filter(function(t){return tstate(t)[0]==="working"}).length,cs=0;S.tasks.forEach(function(t){cs+=tcost(t)});var gi=gitInfo();
    sb='<div class="sbar"><span class="sb ok">&#9679; connected</span><span class="sb">'+(S.repoOn?"acme/shop-app":"no repo")+'</span><span class="sb mono">main@'+gi.sha+'</span><span class="sb">'+on+'/'+S.machines.length+' workers</span><span class="sb">'+wk+' working</span><span class="sb">'+money(cs)+' today</span><span class="grow"></span><button class="sbk" data-a="palette"><kbd>&#8984;K</kbd> command palette</button></div>'}
  return '<section class="pane broker" aria-label="This website">'+hd+'<div class="pane-b">'+body+sb+'</div></section>';
}

/* ---------- the app on a worker ---------- */
function cliText(m){
  var l=load(m),u=run(m);
  return '<span class="dim">$ muster status</span>\nMachine     '+m.name+'\nWebsite     muster.example · '+(m.status==="sleeping"?"disconnected":connText(m).toLowerCase())+'\nTrusted     yes, renews by itself\nSessions    '+u+' of '+m.slots+' running\nLoad        '+l.cpu+'% CPU, '+l.mem+'% memory\nProtection  '+m.sandbox+'\nRemote access  '+(m.termAllowed?"on":"off")+'\nNew tasks   '+(m.accept?"accepted":"paused")+
   '\n\n<span class="dim">$ muster sessions</span>\n'+(S.tasks.filter(function(t){return t.mid===m.id&&t.status!=="merged"&&t.status!=="done"&&!t.stopped}).map(function(t){return t.id+"  "+t.agent+"  "+tstate(t)[1].toLowerCase()+"  ~/muster/"+t.id}).join("\n")||"(no sessions)")+'\n\n<span class="dim">$ muster logs --tail 5</span>\n'+(S.wire.filter(function(w){return w.a===nid(m.id)||w.b===nid(m.id)}).slice(0,5).map(function(w){return w.t+"  "+nname(w.a)+" -> "+nname(w.b)+"  "+w.x}).join("\n")||"(nothing yet)");
}
function wid(){if(S.pend)return "W-01";var m=M(S.wm);if(m&&m.status==="sleeping")return "W-05";return {status:"W-02",settings:"W-03",cli:"W-04"}[S.wtab]||"W-02"}
function paneWorker(){
  var tabsm=S.machines.filter(function(m){return !(S.pend&&S.pend.tp.id===m.id)}).map(function(m){return '<button class="chip" data-a="wm" data-v="'+m.id+'" aria-pressed="'+(S.wm===m.id&&!S.pend)+'">'+esc(m.name)+'</button>'}).join("")+(S.pend?'<button class="chip" aria-pressed="true">'+esc(S.pend.tp.name)+' (setting up)</button>':"");
  var head='<div class="pane-h"><span class="dots"><i></i><i></i><i></i></span><b>'+(window.__MAC?((S.pend&&S.pend.tp.id!=="mac")?"Another computer · "+esc(S.pend.tp.name):(S.pend?"Terminal":"Muster Worker · "+(M("mac")?M("mac").name:"macbook-air"))):"App on your worker")+'</b><span class="pill">'+wid()+'</span></div>';
  var body="";
  if(S.pend){
    var w=S.wiz;var osName={macos:"Terminal on your Mac",windows:"PowerShell on your PC",linux:"a terminal on your server"}[w.os];
    var ok=S.pend.lines.length&&(w.phase==="checks"||w.phase==="done");
    body='<div class="wbody"><div class="eyebrow">'+esc(osName)+'</div><div class="cli">'+(S.pend.lines.length?S.pend.lines.map(function(l){return esc(l)}).join("\n"):'<span class="dim">Waiting. Paste the command from the website here.</span>')+'</div>'+
     (w.phase==="confirm"?'<div class="notice">Check that the code above matches the website: <b>'+CODE+'</b>. Then confirm on the website.</div>':"")+(window.__MAC&&w.phase==="waiting"?'<div class="row"><button class="btn primary" data-a="wizrun">Paste and run</button></div>':"")+
     (ok&&w.phase==="done"?'<div class="wsec"><b>Paired and trusted.</b><span class="muted" style="font-size:12px">On '+({macos:"a Mac this lives in the menu bar",windows:"Windows this lives in the system tray",linux:"Linux this runs as a service you control with the muster command"})[w.os]+'.</span></div>':"")+'</div>';
  }else if(!S.machines.length){
    body='<div class="wbody"><div class="empty"><p><b>Nothing here yet.</b></p><p>This is the small app that runs on each of your computers. Add a worker from the website.</p></div></div>';
  }else{
    var m=M(S.wm)||S.machines[0];S.wm=m.id;
    if(m.status==="sleeping"){body='<div class="wbody"><div class="asleep"><b>'+esc(m.name)+' is asleep</b><span>The lid is closed. The app is paused and nothing is running.</span><span>It reconnects by itself when the computer wakes.</span></div><div class="row"><button class="btn sm demo-only" data-a="lid" data-v="'+m.id+'">Demo: open the lid</button></div></div>'}
    else{
      var l=load(m),mine=S.tasks.filter(function(t){return t.mid===m.id}),tabs=[["status","Status"],["settings","Settings"],["cli","Command line"]].map(function(x){return '<button class="chip" data-a="wtab" data-v="'+x[0]+'" aria-pressed="'+(S.wtab===x[0])+'">'+x[1]+'</button>'}).join("");
      var inner="";
      if(S.wtab==="status"){
        inner='<div class="wsec"><div class="wtop"><h3>'+esc(connText(m))+'</h3>'+st("ready","Trusted")+'</div><p class="muted" style="font-size:12px">'+(m.accept?"Accepting new tasks.":"Paused: not accepting new tasks.")+'</p></div>'+
         (function(){var act=mine.filter(function(t){return t.status!=="merged"&&t.status!=="done"&&!t.stopped}),fin=mine.length-act.length;return '<div class="wsec"><div class="wtop"><h3>Sessions on this worker</h3><span class="pill">'+run(m)+' of '+m.slots+' slots</span></div>'+(act.length?act.map(function(t){return '<div class="srow"><span><b>'+esc(t.id)+'</b> · '+esc(t.agent)+' · '+esc(t.short||t.title)+'<br><span class="muted s mono">terminal + worktree ~/muster/'+esc(t.id)+'</span></span>'+tpill(t)+'</div>'}).join(""):'<div class="muted" style="font-size:13px">No sessions. This worker is idle.</div>')+(fin?'<div class="muted s">'+fin+' finished session'+(fin===1?"":"s")+' closed.</div>':"")+'<p class="muted" style="font-size:12px">One session is one agent process in its own terminal. The conversation stays on this worker. The website only sees state and timing.</p></div>'})()+
         '<div class="wsec"><h3>Context</h3>'+(m.context?'<div><b>'+esc(m.context.role)+'</b></div>'+(m.context.text?'<div class="muted" style="font-size:12px">'+esc(m.context.text)+'</div>':"")+(m.context.file?'<div class="mono s">file: ~/'+esc(m.context.file)+' (read at each session start)</div>':""):'<div class="muted" style="font-size:12px">No context. This is a general worker.</div>')+'<p class="muted" style="font-size:12px">From the website, from a file here, or both. New sessions start with it.</p></div>'+
         '<div class="wsec"><h3>Load</h3><div class="meter"><span>CPU</span><div class="bar"><div style="width:'+l.cpu+'%"></div></div><span>'+l.cpu+'%</span></div><div class="meter"><span>Memory</span><div class="bar"><div style="width:'+l.mem+'%"></div></div><span>'+l.mem+'%</span></div></div>'+
         '<div class="wsec"><h3>Protection</h3>'+st(m.strong?"ready":"need",m.sandbox)+'<div class="muted" style="font-size:12px">'+(m.strong?"Agents change files only in their own copy of the repo. They cannot read ~/.ssh, cloud keys or browser profiles. Network access starts closed.":"Agents on this worker are not sandboxed. They can read anything your user can.")+'</div></div>'+
         '<div class="wsec"><h3>Agents and accounts</h3>'+m.agents.map(function(a){return '<div class="srow"><span><b>'+esc(a[0])+'</b> · '+esc(a[1])+'</span><span class="muted">'+esc(a[2])+'</span></div>'}).join("")+'<p class="muted" style="font-size:12px">'+(m.agentLogin==="own"?"Agents here use the login already on this worker.":"No login is stored here. A task borrows a session from the website for a short lease.")+'</p></div>';
      }else if(S.wtab==="settings"){
        inner='<div class="wsec"><h3>This worker</h3><label class="tog"><input type="checkbox" data-wset="awake" '+(m.awake?"checked":"")+'><span>Stay awake while a task runs</span></label><label class="tog"><input type="checkbox" data-wset="login" '+(m.login?"checked":"")+'><span>Start at login</span></label><label class="tog"><input type="checkbox" data-wset="accept" '+(m.accept?"checked":"")+'><span>Accept new tasks</span></label><label class="tog"><input type="checkbox" data-wset="termAllowed" '+(m.termAllowed?"checked":"")+'><span>Allow remote access (terminal, files, ports)<br><span class="muted" style="font-size:12px">Off by default. Someone at this worker can turn it on without a passkey.</span></span></label></div>'+
         '<div class="wsec"><h3>Updates</h3><div class="srow"><span>muster 0.4.2</span>'+st("ready","Up to date")+'</div><p class="muted" style="font-size:12px">Updates are signed and wait until no task is running.</p></div>'+
         '<div class="row"><button class="btn sm bad" data-a="removew" data-v="'+m.id+'">Remove this worker</button></div>';
      }else inner='<div class="cli">'+cliText(m)+'</div>';
      body='<div class="wbody"><div class="row" style="justify-content:space-between"><b>'+esc(m.name)+'</b><span class="pill">'+esc(m.os)+'</span></div><div class="muted s">This window is one worker: this worker only. Each task runs inside it as its own agent session, with its own terminal and worktree. Your other workers have their own app.</div><div class="stabs">'+tabs+'</div>'+inner+'</div>';
    }
  }
  return '<section class="pane worker" aria-label="The app on your worker">'+head+(window.__MAC?'':'<div class="mtabs">'+tabsm+'</div>')+'<div class="pane-b">'+body+'</div></section>';
}

/* ---------- screen map and overlays ---------- */
function openAny(){S.mode="both";S.wiz=null;S.pend=null;var ok=["macos","windows","linux"].some(function(o){return openWizard(o)});if(!ok)toast("All three example workers are added")}
function wizTo(ph){
  if(!S.wiz)openAny();var w=S.wiz;if(!w)return;
  if(ph==="confirm"){wizRun()}
  else if(ph==="checks"){wizRun();var was=S.instant;S.instant=true;wizConfirm();S.instant=was;if(S.wiz&&S.wiz.phase==="done"){S.wiz.phase="checks";S.pend.lines=S.pend.lines.slice(0,6)}}
  else if(ph==="done"){var was2=S.instant;S.instant=true;wizRun();wizConfirm();S.instant=was2}
  else if(ph==="firewall"||ph==="expired"){wizFail(ph)}
}
var SCREENS=[
 ["Website","S-01","Landing and sign-up","The first page. Continue with GitHub.",0,function(){S.mode="broker"}],
 ["Website","S-02","Add a worker: waiting for the computer","The command with its code, and what the computer will do.",1,function(){S.mode="both";S.view="machines";if(!S.wiz)openAny()}],
 ["Website","S-02","Add a worker: confirm the code","The computer found the website. You confirm both sides show the same code.",1,function(){S.mode="both";openAny();wizTo("confirm")}],
 ["Website","S-02","Add a worker: setup check","Checks tick while the worker finishes.",1,function(){S.mode="both";openAny();wizTo("checks")}],
 ["Website","S-02","Add a worker: paired and trusted","Success, with the choice to keep it available after a restart.",1,function(){S.mode="both";openAny();wizTo("done")}],
 ["Website","S-02","Add a worker: blocked by a firewall","What failed, why, one fix, and a way to copy details for IT.",1,function(){S.mode="both";openAny();wizTo("firewall")}],
 ["Website","S-02","Add a worker: code expired","A new code is one click away. Nothing was installed.",1,function(){S.mode="both";openAny();wizTo("expired")}],
 ["Website","S-03","Connect your accounts","GitHub on one repository, then Claude and Codex, signed in once.",2,function(){S.mode="broker";S.stage="repo";S.repoPhase=1;S.ghDone=false;S.repoOn=false;S.acc={claude:null,codex:null}}],
 ["Website","S-03","Accounts connected, ready to continue","All three connected. Continue opens the app.",2,function(){S.mode="broker";S.stage="repo";S.repoPhase=1;ghAuth();connectAcc("claude");connectAcc("codex")}],
 ["Website","S-04","Home: first time, no worker","An empty state with one action.",1,function(){S.mode="broker";S.stage="app";S.view="home";S.wiz=null;S.pend=null}],
 ["Website","S-04","Home: nothing needs you","The chat with a calm summary line.",4,function(){S.mode="broker";nav("home")}],
 ["Website","S-04","Home: something needs you","Approvals appear on top with Approve and Deny on the row.",9,function(){S.mode="broker";nav("home")}],
 ["Website","S-05","Tasks","One list, grouped by what needs you.",8,function(){S.mode="broker";nav("tasks");S.tsel=null;S.tfiles=false;S.tgit=false}],
 ["Website","S-06","Task: conversation","What the agent did, questions it asked, pause, steer, stop.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="conversation"}],
 ["Website","S-06","Task: changes","Pull request, changed files, and the history graph.",10,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="changes"}],
 ["Website","S-06","Task: files","Large files the task produced.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-102";S.ttab="files"}],
 ["Website","S-06","Task: details","What the task may do, its check, and activity details.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="details"}],
 ["Website","S-06","Task: failed","The state a task shows when it cannot finish.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="conversation";var t=T("t-101");if(t){t.status="failed";t.stopped=false}}],
 ["Website","S-07","All files","Large files across tasks, kept apart from Git.",8,function(){S.mode="broker";nav("tasks");S.tsel=null;S.tfiles=true}],
 ["Website","S-08","Workers","Cards with state, connection, tasks, and the last 24 hours.",8,function(){S.mode="broker";nav("machines")}],
 ["Website","S-08","Workers: one asleep","Asleep is neutral and says what will resume.",12,function(){S.mode="broker";nav("machines")}],
 ["Website","S-09","Worker: overview","State, connection, protection, logins, tasks.",8,function(){S.mode="broker";nav("machines");S.msel="win";S.mtab="overview"}],
 ["Website","S-09","Worker: remote access","Off by default. Turning it on asks for a passkey.",8,function(){S.mode="broker";nav("machines");S.msel="win";S.mtab="remote"}],
 ["Website","S-09","Worker: activity","What this worker and the website exchanged, in plain words.",8,function(){S.mode="broker";nav("machines");S.msel="win";S.mtab="activity"}],
 ["Website","S-10","Settings: connections","GitHub, Claude and Codex accounts, the vault, and active leases.",8,function(){S.mode="broker";nav("settings");S.stab="connections"}],
 ["Website","S-10","Settings: policy","Agent-to-agent calls, what they may do, remote terminal rules.",4,function(){S.mode="broker";nav("settings");S.stab="policy"}],
 ["Website","S-10","Settings: storage","Where large files go and how long they are kept.",8,function(){S.mode="broker";nav("settings");S.stab="storage"}],
 ["Website","S-10","Settings: audit log","Every task, message, lease and terminal session.",8,function(){S.mode="broker";nav("settings");S.stab="audit"}],
 ["Website","S-10","Settings: account","Sign-in, where the communicator runs, privacy, notifications.",4,function(){S.mode="broker";nav("settings");S.stab="account"}],
 ["Website","S-11","Settings: advanced","How it connects, activity details, and the two-sided layout.",8,function(){S.mode="broker";nav("settings");S.stab="advanced"}],
 ["Worker app","W-01","Install terminal","What you see on the computer while it pairs.",1,function(){S.mode="both";openAny();wizTo("confirm")}],
 ["Worker app","W-02","Status","Connection, tasks, load, protection, logins.",8,function(){S.mode="worker";S.wm="win";S.wtab="status"}],
 ["Worker app","W-03","Settings","Stay awake, start at login, remote access toggle, updates.",8,function(){S.mode="worker";S.wm="win";S.wtab="settings"}],
 ["Worker app","W-04","Command line","The same status as text.",8,function(){S.mode="worker";S.wm="win";S.wtab="cli"}],
 ["Website","S-06","Task: waiting for another task","Queued because another task owns the same files.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="conversation";var t=T("t-101");if(t){t.status="queued";t.blocked="t-100"}}],
 ["Website","S-06","Task: paused","Paused by you, with Resume.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="conversation";var t=T("t-101");if(t){t.status="working";t.paused=true}}],
 ["Website","S-06","Task: stopped","Stopped by you. The branch keeps what was done.",8,function(){S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="conversation";var t=T("t-101");if(t){t.status="working";t.stopped=true}}],
 ["Website","S-12","Git history","Branches and history of the repository: main, one branch per task, pull requests, merges.",12,function(){S.mode="broker";nav("tasks");S.tsel=null;S.tgit=true}],
 ["Worker app","W-05","Asleep","What the app shows when the lid is closed.",12,function(){S.mode="both";S.wm="mac";var mm=M("mac");if(mm){mm.status="sleeping";mm.seen="just now"}}]];
function jump(i){
  var s=SCREENS[+i];if(!s)return;
  if(s[4]===1){init();signup();S.modal=null;s[5]();return}
  if(s[4]===0&&S.step>0)init();
  if(S.step<s[4])ff(s[4]);
  S.modal=null;s[5]();
}
function palItems(){
  var q=(S.pal&&S.pal.q||"").toLowerCase(),L=[];
  [["home","Home","g h"],["machines","Workers","g m"],["settings","Settings","g s"]].forEach(function(x){L.push({g:"Go to",t:x[1],k:x[2],f:function(){nav(x[0])}})});
  L.push({g:"Go to",t:"Git history",k:"",f:function(){nav("tasks");S.tgit=true}});
  L.push({g:"Go to",t:"All files",k:"",f:function(){nav("tasks");S.tfiles=true}});
  L.push({g:"Do",t:"Ask the communicator something",k:"",f:function(){nav("home");later(60,function(){var i=document.getElementById("cin");if(i)i.focus()})}});
  L.push({g:"Do",t:"Add a worker",k:"",f:function(){nav("machines");if(S.account)runAdd()}});
  L.push({g:"Do",t:"Switch light / dark theme",k:"",f:function(){var el=document.querySelector("#proto");if(el&&el.classList)el.classList.toggle("light")}});
  S.tasks.forEach(function(t){L.push({g:"Task",t:t.id+"  "+t.title,k:"",f:function(){nav("tasks");S.tsel=t.id;S.ttab="conversation"}})});
  S.machines.forEach(function(m){L.push({g:"Worker",t:m.name,k:"",f:function(){nav("machines");S.msel=m.id;S.mtab="overview"}})});
  return L.filter(function(x){return !q||(x.g+" "+x.t).toLowerCase().indexOf(q)>=0}).slice(0,10);
}
function runAdd(){var os=!M("mac")?"macos":(!M("win")?"windows":"linux");if(!S.wiz)openWizard(os)}
function vModal(){
  var m=S.modal;if(S.pal)m={type:"palette"};if(!m)return"";
  if(m.type==="passkey")return '<div class="overlay"><div class="modal"><h2>'+esc(m.title)+'</h2><p class="muted">'+esc(m.text)+'</p><div class="row"><button class="btn primary" data-a="passkey">Use passkey (simulated)</button><button class="btn" data-a="mclose">Cancel</button></div></div></div>';
  if(m.type==="control"){var ct=T(m.id);return '<div class="overlay"><div class="modal"><h2>Take control of '+esc(m.id)+'?</h2><p class="muted">Your keystrokes go straight to the agent on '+esc(ct?M(ct.mid).name:"")+', like typing in its terminal tab. Whoever is at that tab sees them. This is recorded in the audit log.</p><div class="row"><button class="btn primary" data-a="ctlok">Take control</button><button class="btn" data-a="mclose">Cancel</button></div></div></div>'}
  if(m.type==="remove"){var mc=M(m.id);return '<div class="overlay"><div class="modal"><h2>Remove '+esc(mc.name)+'?</h2><p class="muted">It stops being trusted right away, tasks on it stop, and the computer must be connected again to come back. This cannot be undone.</p><div class="row"><button class="btn bad" data-a="removeok" data-v="'+mc.id+'">Remove it</button><button class="btn" data-a="mclose">Keep it</button></div></div></div>'}
  if(m.type==="tour"){
    var F=[["Talk to one assistant","Ask in plain words. It splits the work and picks a worker for each part.","S-04"],
     ["Use your own workers","Home Mac, office PC, home server. Each uses its own signed-in agent.","S-08"],
     ["Add a worker with one command","A code you confirm on both sides. Then it is trusted and checked.","S-02"],
     ["Work in parallel on one repository","Each task has its own branch and owned paths, so they do not collide.","S-12"],
     ["Review as a pull request","Tests, changed files, history. You merge.","S-06"],
     ["Approve risky steps from your phone","Installing or deleting waits for you.","S-04"],
     ["Large files stay out of Git","Saved in your storage and listed under the task.","S-07"],
     ["Agents ask each other","A worker asks the assistant, which answers from your rules.","S-06"],
     ["Remote terminal without SSH","Off by default. A passkey turns it on, and it is recorded.","S-09"],
     ["Sleeping workers pause and resume","Close the lid and nothing is lost.","S-08"],
     ["See how it is connected","Which traffic goes direct and which via the website.","S-11"],
     ["The app on each worker","Status, settings and command line, with the same truth as the website.","W-02"]];
    return '<div class="overlay"><div class="modal wide"><div class="row" style="justify-content:space-between"><h2>What it can do</h2><button class="btn sm" data-a="mclose">Close</button></div><p class="muted">Each function, and the screen where you can see it. Show me loads example data and opens that screen.</p>'+F.map(function(f){return '<div class="maprow"><div><b>'+esc(f[0])+'</b><div class="muted" style="font-size:12px">'+esc(f[1])+'</div></div><button class="btn sm" data-a="jumpid" data-v="'+f[2]+'">Show me</button></div>'}).join("")+'</div></div>'}
  if(m.type==="oauth"){var nm=m.p==="claude"?"Claude":"ChatGPT";return '<div class="overlay"><div class="modal"><h2>Sign in with '+nm+'</h2><p class="muted">Muster asks to use your '+(m.p==="claude"?"Claude":"Codex")+' account to run '+(m.p==="claude"?"Claude Code":"Codex")+' on your workers. You sign in here once. The session is kept encrypted in the vault of this website and lent to a worker only while a task runs.</p><div class="row"><button class="btn primary" data-a="oauthok">Allow</button><button class="btn" data-a="mclose">Cancel</button></div><p class="muted s">This is a simulated sign-in page.</p></div></div>'}
  if(m.type==="palette"){var its=palItems(),sel=Math.min(S.pal.sel,Math.max(0,its.length-1));
    return '<div class="overlay palov"><div class="scrim" data-a="palclose"></div><div class="pal" role="dialog" aria-label="Command palette"><div class="palq"><span class="pp">&gt;</span><input id="palin" type="text" placeholder="Type a command or search tasks, workers, pages" value="'+esc(S.pal.q)+'" autocomplete="off"></div><div class="palist">'+(its.length?its.map(function(x,i){return '<button class="pali" data-a="palrun" data-v="'+i+'" aria-selected="'+(i===sel)+'"><span class="plg">'+esc(x.g)+'</span><span class="ell">'+esc(x.t)+'</span>'+(x.k?'<kbd>'+esc(x.k)+'</kbd>':"")+'</button>'}).join(""):'<div class="muted s" style="padding:14px">No match.</div>')+'</div><div class="palfoot"><span><kbd>&uarr;</kbd><kbd>&darr;</kbd> move</span><span><kbd>&crarr;</kbd> run</span><span><kbd>esc</kbd> close</span></div></div></div>'}
  if(m.type==="screens"){
    var groups=["Website","Worker app"].map(function(g){return '<div><div class="eyebrow" style="margin:8px 0 2px">'+g+'</div>'+SCREENS.map(function(s,i){return s[0]===g?'<div class="maprow"><div><b><span class="pill" style="margin-right:6px">'+s[1]+'</span>'+esc(s[2])+'</b><div class="muted" style="font-size:12px">'+esc(s[3])+'</div></div><button class="btn sm" data-a="jump" data-v="'+i+'">Open</button></div>':""}).join("")+'</div>'}).join("");
    return '<div class="overlay"><div class="modal wide"><div class="row" style="justify-content:space-between"><h2>Screen map</h2><button class="btn sm" data-a="mclose">Close</button></div><p class="muted">Every screen and state in the product. Each button loads example data and opens that screen.</p>'+groups+'</div></div>'}
  return"";
}
function vPhone(){
  if(!S.phone)return"";
  var items=S.inbox.filter(function(i){return i.state==="open"});
  return '<div class="phone" role="dialog" aria-label="Phone"><div class="scr"><div class="row" style="justify-content:space-between"><span class="mono muted">9:41</span><button class="btn sm" data-a="phoneclose" aria-label="Close phone view">Close</button></div><b>Needs you ('+items.length+')</b>'+
    (items.map(function(i){return '<div class="card" style="padding:10px"><b style="font-size:13px">'+esc(i.title)+'</b><div class="muted" style="font-size:12px">'+esc(i.detail)+'</div>'+(i.cmd?'<div class="code" style="margin:6px 0">'+esc(i.cmd)+'</div>':"")+'<div class="row" style="margin-top:6px">'+(i.kind==="approval"?'<button class="btn sm good" data-a="ok" data-v="'+i.id+'">Approve</button><button class="btn sm bad" data-a="no" data-v="'+i.id+'">Deny</button>':'<button class="btn sm primary" data-a="phoneopen">Review</button>')+'</div></div>'}).join("")||'<p class="muted" style="font-size:13px">Nothing is waiting. '+S.machines.length+' worker'+(S.machines.length===1?"":"s")+' online, $1.31 spent today.</p>')+'</div></div>';
}

/* ---------- render and events ---------- */
function dockHtml(){
  var G=function(id,a,b){return '<linearGradient id="'+id+'" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="'+a+'"/><stop offset="1" stop-color="'+b+'"/></linearGradient>'};
  var I=[
   ["Finder",'<svg viewBox="0 0 48 48"><defs>'+G("fa","#7fd0ff","#3b9cf5")+G("fb","#2f7fe8","#1b57c8")+'</defs><rect width="48" height="48" fill="url(#fa)"/><path d="M24 0h24v48H27c-2-9 2-14 0-22C25 17 28 8 24 0z" fill="url(#fb)"/><path d="M24 0c4 8 1 17 3 26 2 8-2 13 0 22" stroke="#fff" stroke-opacity=".55" stroke-width="1.4" fill="none"/><path d="M14 13v7M34 13v7" stroke="#0b2a55" stroke-width="2.6" stroke-linecap="round"/><path d="M12 33c6 6 18 6 24 0" stroke="#0b2a55" stroke-width="2.6" fill="none" stroke-linecap="round"/></svg>',0],
   ["Launchpad",'<svg viewBox="0 0 48 48"><defs>'+G("la","#f3f4f6","#c7cbd3")+'</defs><rect width="48" height="48" fill="url(#la)"/><g><rect x="9" y="9" width="8" height="8" rx="2" fill="#f87171"/><rect x="20" y="9" width="8" height="8" rx="2" fill="#fbbf24"/><rect x="31" y="9" width="8" height="8" rx="2" fill="#34d399"/><rect x="9" y="20" width="8" height="8" rx="2" fill="#60a5fa"/><rect x="20" y="20" width="8" height="8" rx="2" fill="#a78bfa"/><rect x="31" y="20" width="8" height="8" rx="2" fill="#f472b6"/><rect x="9" y="31" width="8" height="8" rx="2" fill="#fb923c"/><rect x="20" y="31" width="8" height="8" rx="2" fill="#2dd4bf"/><rect x="31" y="31" width="8" height="8" rx="2" fill="#94a3b8"/></g></svg>',0],
   ["Chrome",'<svg viewBox="0 0 48 48"><rect width="48" height="48" fill="#fff"/><circle cx="24" cy="24" r="17" fill="#ea4335"/><path d="M24 24L9.3 15.5A17 17 0 0 0 16 39.5z" fill="#34a853"/><path d="M24 24L16 39.5A17 17 0 0 0 41 24z" fill="#fbbc05"/><path d="M24 24h17A17 17 0 0 0 9.3 15.5z" fill="#ea4335"/><circle cx="24" cy="24" r="8.5" fill="#fff"/><circle cx="24" cy="24" r="6.4" fill="#4285f4"/></svg>',1],
   ["Notes",'<svg viewBox="0 0 48 48"><rect width="48" height="48" fill="#fff"/><rect width="48" height="13" fill="#fcd34d"/><path d="M8 23h32M8 30h32M8 37h22" stroke="#d1d5db" stroke-width="1.6"/></svg>',0],
   ["Terminal",'<svg viewBox="0 0 48 48"><defs>'+G("ta","#3f3f46","#0b0b0d")+'</defs><rect width="48" height="48" fill="url(#ta)"/><rect x=".8" y=".8" width="46.4" height="46.4" rx="10" fill="none" stroke="#fff" stroke-opacity=".25"/><path d="M12 17l8 7-8 7" stroke="#e5e7eb" stroke-width="3" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M24 33h12" stroke="#e5e7eb" stroke-width="3" stroke-linecap="round"/></svg>',0],
   ["Code",'<svg viewBox="0 0 48 48"><defs>'+G("va","#3aa0ff","#0a62c9")+'</defs><rect width="48" height="48" fill="url(#va)"/><path d="M33 10l-17 15 17 15 4-2V12z" fill="#fff" fill-opacity=".95"/><path d="M16 25l-7-6v12z" fill="#fff" fill-opacity=".8"/></svg>',0],
   ["Mesh",'<svg viewBox="0 0 48 48"><defs>'+G("ma","#7b7ff5","#4338ca")+'</defs><rect width="48" height="48" fill="url(#ma)"/><path d="M14 24L34 14M14 24L34 34" stroke="#fff" stroke-opacity=".85" stroke-width="2.4"/><circle cx="14" cy="24" r="5" fill="#fff"/><circle cx="34" cy="14" r="5" fill="#fff"/><circle cx="34" cy="34" r="5" fill="#fff"/></svg>',1]
  ];
  var trash='<svg viewBox="0 0 48 48"><defs>'+G("xa","#eef0f4","#b9bfca")+'</defs><rect width="48" height="48" fill="url(#xa)"/><path d="M15 15h18l-1.6 20a3 3 0 0 1-3 2.7H19.6a3 3 0 0 1-3-2.7z" fill="#fff" fill-opacity=".55" stroke="#7c8494" stroke-width="1.8"/><path d="M13 15h22M20 15v-3h8v3" stroke="#7c8494" stroke-width="1.8" fill="none"/><path d="M21 21v11M24 21v11M27 21v11" stroke="#7c8494" stroke-width="1.4"/></svg>';
  return '<div class="dock" aria-hidden="true">'+I.map(function(x){return '<span class="di" title="'+x[0]+'">'+x[1]+(x[2]?'<i class="run"></i>':'')+'</span>'}).join("")+'<i class="dsep"></i><span class="di" title="Trash">'+trash+'</span></div>';
}
function render(){
  var ae=document.activeElement,id=ae&&ae.id,val=ae&&ae.value,ss=ae&&ae.selectionStart;
  var next=S.step<13?STEPS[S.step]:"";
  var top='<div class="top"><span class="pill">Prototype · example data</span><div class="modes" role="group" aria-label="What to show">'+[["broker","Website"],["both","Both sides"],["worker","App on a worker"]].map(function(x){return '<button class="chip" data-a="mode" data-v="'+x[0]+'" aria-pressed="'+(S.mode===x[0])+'">'+x[1]+'</button>'}).join("")+'</div><button class="btn sm" data-a="screens">Screen map</button><button class="btn sm" data-a="tour">What it can do</button><span class="grow"></span>'+(S.repoOn?'<span class="pill info" title="One repository for now">acme/shop-app · main</span>':"")+'<button class="btn sm" data-a="phone">Phone view</button><button class="btn sm" data-a="hidectl" title="Hide this bar so only the product is on screen">Hide demo controls</button></div>';
  var demo='<div class="demo"><b>Demo '+Math.min(S.step+1,13)+' of 13</b><span class="pill">'+(S.step<5?"Setting up":"Working")+'</span><span>'+(S.step<13?"Next: "+esc(next):"Demo complete")+'</span><span class="grow"></span><button class="btn primary sm" data-a="step" '+(S.step>=13?"disabled":"")+'>Do it</button><button class="btn sm" data-a="reset">Reset</button></div>';
  if(window.__MAC&&M("mac")&&!S.pend)S.wm="mac";var em=window.__MAC?((S.trayhide||(!M("mac")&&!S.pend))?'broker':'both'):S.mode;var mm=M("mac"),tdot=!mm?"off":(mm.status==="sleeping"?"off":(run(mm)>0?"work":"ok"));
  var menubar=window.__MAC?'<div class="menubar"><button class="ap" data-a="apple" aria-label="Apple menu">&#63743;</button>'+(S.applemenu?'<div class="applemenu"><div class="ami">About This Mac</div><div class="ami">System Settings…</div><hr><button class="ami" data-a="sleepmac">Sleep</button></div>':"")+'<b>Chrome</b><span class="mi">File</span><span class="mi">Edit</span><span class="mi">View</span><span class="mi">History</span><span class="mi">Window</span><span class="mi">Help</span><span class="grow"></span><button class="tray" data-a="tray" aria-label="Muster worker menu on this Mac" title="Click: show or hide the Muster Worker window"><svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true"><circle cx="3" cy="8" r="1.8" fill="currentColor"/><circle cx="13" cy="3" r="1.8" fill="currentColor"/><circle cx="13" cy="13" r="1.8" fill="currentColor"/><path d="M3 8L13 3M3 8L13 13" stroke="currentColor" stroke-width="1.3" fill="none"/></svg><i class="td '+tdot+'"></i></button><span class="mi">Wi-Fi</span><span class="mi">Wed 9:41</span></div>':"";
  var hid=S.hidectl;
  /* re-render replaces the DOM; remember scroll offsets so live ticks do not jump the page */
  var skey=S.view+"|"+S.tsel+"|"+S.tgit+"|"+S.tfiles+"|"+S.msel+"|"+S.wm+"|"+S.pt+"|"+S.stab+"|"+S.wtab,keep={},same=(render._k===skey);render._k=skey;
  /* key every scrolled element by its tag+class and its order among same-keyed elements, so any panel (accounts, activity, task, settings) keeps its offset */
  function skeys(){var c={},out=[];if(!document.querySelectorAll)return out;document.querySelectorAll("#proto-app *").forEach(function(n){if(n.id==="msgs")return;var k=n.tagName+"."+(typeof n.className==="string"?n.className:"");c[k]=(c[k]||0)+1;out.push([k+"#"+c[k],n])});return out}
  skeys().forEach(function(p){if(p[1].scrollTop>0||p[1].scrollLeft>0)keep[p[0]]=[p[1].scrollTop,p[1].scrollLeft]});
  var om=document.getElementById("msgs"),mBottom=!om||(om.scrollHeight-om.scrollTop-om.clientHeight<40),mTop=om?om.scrollTop:0;
  $("#proto-app").innerHTML=menubar+(hid?'<button class="ctlpill" data-a="showctl" title="Show the demo controls">Demo controls</button>':top+demo)+'<div class="stage '+em+'">'+(em!=="worker"?paneBroker():"")+(em!=="broker"?paneWorker():"")+'</div>'+(window.__MAC?dockHtml()+((mm&&mm.status==="sleeping")?'<div class="sleepscr" data-a="lid" data-v="mac"><div><b>Your Mac is asleep</b><span>Click anywhere to wake it</span></div></div>':""):'')+vModal()+vPhone()+(S.toast?'<div class="toast" role="status">'+esc(S.toast)+'</div>':"");
  if(id){var n=document.getElementById(id);if(n){if(val!==undefined&&id!=="hostsel")n.value=val;n.focus();try{n.setSelectionRange(ss,ss)}catch(e){}}}
  var pn=document.getElementById("palin");if(S.pal&&pn&&document.activeElement!==pn){pn.focus();try{pn.setSelectionRange(pn.value.length,pn.value.length)}catch(e){}}
  if(same&&Object.keys(keep).length)skeys().forEach(function(p){var v=keep[p[0]];if(v){p[1].scrollTop=v[0];p[1].scrollLeft=v[1]}});
  var ms=document.getElementById("msgs");if(ms)ms.scrollTop=(mBottom||!same)?ms.scrollHeight:mTop;
}

/* ---------- @mention: talk straight to a worker or a session ---------- */
function mentionOpts(){
  var m=/(^|\s)@([\w-]*)$/.exec(S.draft||"");if(!m||S.stage!=="app")return null;
  var q=m[2].toLowerCase(),L=[];
  S.machines.forEach(function(x){L.push({v:x.name,kind:"worker",sub:x.os+" · "+mstate(x)[1].toLowerCase()})});
  if(S.host==="site")L.push({v:"built-in-worker",kind:"worker",sub:"next to this website"});
  S.tasks.forEach(function(t){L.push({v:t.id,kind:"session",sub:t.title+" · "+(M(t.mid)?M(t.mid).name:"")})});
  L=L.filter(function(x){return !q||x.v.toLowerCase().indexOf(q)===0});
  return L.slice(0,6);
}
function mentionPop(){
  var L=mentionOpts();if(!L||!L.length)return"";
  var sel=Math.min(S.mi||0,L.length-1);
  return '<div class="mpop" role="listbox" aria-label="Mention a worker or session">'+L.map(function(x,i){return '<button class="mopt" role="option" aria-selected="'+(i===sel)+'" data-a="mention" data-v="'+esc(x.v)+'"><span class="mk">'+x.kind+'</span><b>@'+esc(x.v)+'</b><span class="muted s ell">'+esc(x.sub)+'</span></button>'}).join("")+'<div class="mfoot"><kbd>tab</kbd> complete <kbd>&crarr;</kbd> send</div></div>';
}
function findTarget(name){
  var n=name.toLowerCase();
  var m=S.machines.filter(function(x){return x.name.toLowerCase()===n})[0];if(m)return {k:"worker",m:m};
  if(n==="built-in-worker"&&S.host==="site")return {k:"worker",m:SITE};
  var t=S.tasks.filter(function(x){return x.id.toLowerCase()===n})[0];if(t&&M(t.mid))return {k:"session",t:t,m:M(t.mid)};
  return null;
}
function workerReply(m,text){
  var tx=text.toLowerCase();
  var mine=S.tasks.filter(function(t){return t.mid===m.id&&(t.status==="working"||t.status==="needs_input"||t.status==="in_review")});
  if(/status|doing|working|busy/.test(tx))return mine.length?"Working on "+mine.map(function(t){return t.id+" ("+curStep(t).toLowerCase()+")"}).join(", ")+".":"Idle. Nothing is running here.";
  if(/test/.test(tx))return "Ran npm test in a fresh worktree: 24 passed, 0 failed.";
  if(/pull|git|branch/.test(tx))return "On main@a1b2c3d. "+(mine.length?"Branches: "+mine.map(function(t){return t.branch}).join(", ")+".":"No task branch is open.");
  return "Got it. I will handle that in my current session and tell you when it is done.";
}
function sendMention(tg,text){
  if(tg.k==="worker"){
    var m=tg.m;wire("browser","broker","relay","message for "+m.name+" (passes through, not stored)");
    S.hub.push({tid:"chat",from:"You",to:m.name,x:text});
    if(m.status==="sleeping"){S.msgs.push({k:"event",x:m.name+" is asleep. The communicator queued your message and delivers it when the worker wakes."});return}
    wire("broker",nid(m.id),"relay","message from you, relayed by the communicator");
    S.msgs.push({k:"event",x:"Communicator delivered your message to "+m.name});
    later(900,function(){S.msgs.push({k:"worker",who:m.name,x:workerReply(m,text)});S.hub.push({tid:"chat",from:m.name,to:"You",x:workerReply(m,text)})});
  }else{
    var t=tg.t,mc=tg.m;wire("browser","broker","relay","steer "+t.id+" on "+mc.name+" (passes through, not stored)");
    S.hub.push({tid:t.id,from:"You",to:t.id,x:text});ev(t,"s","You said: "+text);
    if(mc.status==="sleeping"){S.msgs.push({k:"event",x:mc.name+" is asleep. Your note for "+t.id+" is queued."});return}
    S.msgs.push({k:"event",x:"Sent to the session of "+t.id+" on "+mc.name});
    later(900,function(){ev(t,"c","Noted: "+text);S.msgs.push({k:"worker",who:t.id,x:"Noted. I will take that into account in the next step."})});
  }
}
function send(){
  var v=(S.draft||"").trim();if(!v)return;S.draft="";S.view="home";S.tsel=null;S.msgs.push({k:"user",x:v});
  var mm=/^@([\w-]+)\s+([\s\S]+)$/.exec(v);
  if(mm){var tg=findTarget(mm[1]);if(tg){sendMention(tg,mm[2]);return}S.msgs.push({k:"agent",x:"I cannot find @"+mm[1]+". Workers: "+S.machines.map(function(x){return "@"+x.name}).join(", ")+"."});return}
  wire("browser","broker","relay","chat message (passes through, not stored)");
  if(/which workers|workers are|list (my )?(workers|workers)|\bonline\b/i.test(v)){S.msgs.push({k:"event",x:"Communicator listed your workers"});
    S.msgs.push({k:"agent",x:S.machines.map(function(m){return m.name+" ("+m.where+", "+mstate(m)[1].toLowerCase()+")"}).join(", ")+"."});return}
  if(S.step>=4&&S.step<=6&&/invoice|export|windows|preview/i.test(v)){
    if(!M("win")||!M("mac")){S.msgs.push({k:"agent",x:"I need both a Mac and an office PC for that. Add them under Workers, then ask me again."});return}
    S.step=6;runStep();return}
  S.msgs.push({k:"agent",x:"This prototype only understands the suggested prompts. Try one of them, or press Do it in the demo bar."});
}
var TERM={help:"Commands in this prototype: ls, pwd, git status, whoami, clear",ls:"AGENTS.md  package.json  src  tests",pwd:"/home/me/muster/t-101",whoami:"me","git status":"On branch muster/t-101-invoice-export\nnothing to commit, working tree clean"};
document.addEventListener("click",function(e){
  var b=e.target.closest("[data-a]");if(!b||!b.closest("#proto"))return;var a=b.dataset.a,v=b.dataset.v;
  if(a==="nav"){nav(v)}
  else if(a==="step"){runStep()}
  else if(a==="reset"){init()}
  else if(a==="mode"){S.mode=v}
  else if(a==="screens"){S.modal={type:"screens"}}
  else if(a==="retry"){var rt=T(v);if(rt){rt.status="working";rt.stopped=false;rt.paused=false;rt.failMsg="";ev(rt,"s","Started again");wire("broker",nid(rt.mid),"meta","task.assign "+rt.id+" (retry)")}}
  else if(a==="rerun"){var rr=T(v);var alt=altHost();if(rr&&alt){rr.mid=alt.id;rr.status="working";rr.failMsg="";ev(rr,"s","Moved to "+alt.name);toast("Started again on "+alt.name)}else toast("No other worker is online")}
  else if(a==="gorepo"){S.stage="repo";S.repoPhase=0}
  else if(a==="opengit"){nav("tasks");S.tsel=null;S.tgit=true}
  else if(a==="hidectl"){S.hidectl=true;S.modal=null}
  else if(a==="showctl"){S.hidectl=false}
  else if(a==="mention"){S.draft=(S.draft||"").replace(/@[\w-]*$/,"@"+v+" ");S.mi=0;render();var ci=document.getElementById("cin");if(ci){ci.focus();try{ci.setSelectionRange(ci.value.length,ci.value.length)}catch(e){}}return}
  else if(a==="palette"){S.pal={q:"",sel:0}}
  else if(a==="palclose"){S.pal=null}
  else if(a==="palrun"){var pit=palItems()[+v];S.pal=null;if(pit)pit.f()}
  else if(a==="apple"){S.applemenu=!S.applemenu}
  else if(a==="sleepmac"){S.applemenu=false;var sm=M("mac");if(sm&&sm.status!=="sleeping"){sm.status="sleeping";sm.seen="just now";wire(nid("mac"),"broker","meta","connection closed (lid closed)");if(S.step>=11&&S.step<12)S.step=12}}
  else if(a==="tray"){S.trayhide=!S.trayhide}
  else if(a==="tour"){S.modal={type:"tour"}}
  else if(a==="jumpid"){var ix=-1;SCREENS.forEach(function(sc,i){if(ix<0&&sc[1]===v)ix=i});if(ix>=0)jump(ix)}
  else if(a==="jump"){jump(+v)}
  else if(a==="mclose"){S.modal=null}
  else if(a==="phone"||a==="phoneclose"){S.phone=!S.phone}
  else if(a==="phoneopen"){S.phone=false;S.mode="broker";nav("tasks");S.tsel="t-101";S.ttab="changes";if(T("t-101"))S.step=Math.max(S.step,11)}
  else if(a==="signup"){signup()}
  else if(a==="ghconnect"){S.repoPhase=1}
  else if(a==="ghauth"){ghAuth()}
  else if(a==="connect"){if(v==="claude"||v==="codex")S.modal={type:"oauth",p:v}}
  else if(a==="oauthok"){var op=S.modal&&S.modal.p;if(op)connectAcc(op);S.modal=null}
  else if(a==="disc"){if(S.acc[v]){S.acc[v]=null;addAud("Disconnected "+accName(v))}}
  else if(a==="setupdone"){finishSetup()}
  else if(a==="polpeer"){if(v==="open"||v==="closed")S.pol.peer=v}
  else if(a==="keep"){if(v==="30"||v==="90"||v==="forever")S.store.keep=v}
  else if(a==="audf"){S.audf=v}
  else if(a==="addm"){
    if(S.stage==="landing"||!S.account){toast("Sign up first")}
    else if(S.wiz){S.view="machines"}
    else{var os=!M("mac")?"macos":(!M("win")?"windows":"linux");S.stage="app";if(!openWizard(os))toast("All three example workers are added")}
  }
  else if(a==="wos"){var w=S.wiz;if(w&&w.phase==="waiting"&&TPL[v]&&!M(TPL[v].id)){w.os=v;w.tp=Object.assign({},TPL[v]);w.wmode="wsl";if(v==="windows"){w.tp.os="Windows 11 + WSL2"}S.pend={tp:w.tp,lines:[]};S.wm=w.tp.id}}
  else if(a==="take"){if(T(v))S.modal={type:"control",id:v}}
  else if(a==="ctlok"){var cm0=S.modal&&S.modal.id;if(cm0&&T(cm0)){S.ctl=cm0;addAud("Took control of session "+cm0+" from the website");wire("browser","broker","meta","take control of "+cm0+" (recorded)")}S.modal=null}
  else if(a==="release"){S.ctl=null}
  else if(a==="wscope"){if(S.wiz&&S.wiz.phase==="waiting"&&(v==="computer"||v==="folder")){S.wiz.scope=v;S.pend.lines=[]}}
  else if(a==="wlogin"){if(S.wiz&&S.wiz.phase==="waiting"&&(v==="broker"||v==="own"))S.wiz.login=v}
  else if(a==="loginsrc"){var lm=M(v);if(lm){lm.agentLogin=lm.agentLogin==="own"?"broker":"own";addAud("Agent login on "+lm.name+": "+(lm.agentLogin==="own"?"this worker's own login":"from the website"));toast("New sessions on "+lm.name+" use "+(lm.agentLogin==="own"?"its own login":"the website login"))}}
  else if(a==="wizrun"){wizRun()}
  else if(a==="wizyes"){wizConfirm()}
  else if(a==="wizfail"){wizFail(v)}
  else if(a==="wizretry"){wizRetry()}
  else if(a==="wizcopy"){toast("Details copied (simulated)")}
  else if(a==="wizkeep"){var wm=M(S.wiz&&S.wiz.tp.id);if(wm)wm.login=(v==="yes");toast(v==="yes"?"It will start at login":"It starts only when you run it")}
  else if(a==="wizfinish"){finishWizard()}
  else if(a==="wizcancel"){S.wiz=null;S.pend=null;S.view="machines"}
  else if(a==="chip"){S.draft=v;render();var i=document.getElementById("cin");if(i)i.focus();return}
  else if(a==="send"){send()}
  else if(a==="approve"){approvePlan()}
  else if(a==="nope"||a==="nope2"){toast("That is not part of this prototype")}
  else if(a==="open"){nav("tasks");S.tsel=v;S.ttab=b.dataset.w||"conversation";if(S.mode==="worker")S.mode="broker"}
  else if(a==="back"){S.tsel=null;S.tgit=false;S.tfiles=false}
  else if(a==="tseg"){S.tfiles=(v==="files");S.tgit=(v==="git");S.tsel=null}
  else if(a==="ttab"){S.ttab=v}
  else if(a==="pt"){S.pt=v}
  else if(a==="vault"){nav("home");S.pt="accounts"}
  else if(a==="spause"){var t1=T(v);if(!t1){render();return}t1.paused=!t1.paused;ev(t1,"s",t1.paused?"Paused by you":"Resumed by you");wire("browser","broker","meta",(t1.paused?"pause ":"resume ")+v)}
  else if(a==="sstop"){var t2=T(v);if(!t2){render();return}t2.stopped=true;ev(t2,"s","Stopped by you");wire("browser","broker","meta","stop "+v)}
  else if(a==="ssteer"){var i3=document.getElementById("steerin");var x=i3&&i3.value.trim();if(x&&T(v)){ev(T(v),"c","You steered: "+x);S.steer="";wire("browser","broker","relay","steering message");toast("Sent to the agent")}}
  else if(a==="merge"){merge()}
  else if(a==="ok"||a==="no"){resolve(v,a==="ok"?"approved":"denied")}
  else if(a==="lid"){var m=M(v);if(!m||v==="site"){render();return}m.status=m.status==="sleeping"?"online":"sleeping";m.seen=m.status==="online"?"now":"just now";wire(nid(m.id),"broker","meta",m.status==="online"?"hello (resume)":"connection closed (lid closed)")}
  else if(a==="newchat"){var alt=altHost();if(alt){var was=M(S.host).name;S.old=S.msgs;S.host=alt.id;S.msgs=[{k:"event",x:"New chat on "+alt.name+". Earlier history stays on "+was+"."},{k:"agent",x:"Hi. I run on "+alt.name+(alt.always?", which stays on":"")+". What would you like to do?"}]}}
  else if(a==="cmt"){S.cmt=+v}
  else if(a==="cmtx"){S.cmt=null}
  else if(a==="cmtsend"){var i2=document.getElementById("cmtin");var t=i2&&i2.value.trim();if(t){var tk=T("t-101");ev(tk,"c","Review note on a changed line: "+t);S.cmt=null;wire("browser","broker","relay","review note for the agent");toast("Note sent to the agent")}}
  else if(a==="mopen"){if(!M(v)){render();return}nav("machines");S.msel=v;S.mtab="overview";if(S.mode==="worker")S.mode="both";S.wm=v}
  else if(a==="mback"){S.msel=null}
  else if(a==="ctxsave"){var cm=M(v),cr=document.getElementById("ctxrole"),ct=document.getElementById("ctxtext"),cf=document.getElementById("ctxfile");if(cm&&cr&&ct){var rr2=cr.value.trim(),tt2=ct.value.trim(),ff2=cf?cf.value.trim():"";if(rr2||tt2||ff2){cm.context={role:rr2||"worker",text:tt2,file:ff2};addAud("Context set on "+cm.name+": "+cm.context.role);wire("browser","broker","meta","context saved for "+cm.name);toast("Context saved. New sessions on "+cm.name+" start with it")}else{cm.context=null}}}
  else if(a==="ctxclear"){var cm2=M(v);if(cm2){cm2.context=null;addAud("Context removed from "+cm2.name);toast("Context removed")}}
  else if(a==="mtab"){S.mtab=v}
  else if(a==="rsub"){S.rsub=v}
  else if(a==="wm"){if(M(v))S.wm=v}
  else if(a==="wtab"){S.wtab=v}
  else if(a==="wf"){S.wf=v}
  else if(a==="stab"){S.stab=v}
  else if(a==="setchat"){if(M(v)){S.host=v;toast("The chat will run on "+M(v).name)}}
  else if(a==="enterm"){if(!M(v)){render();return}S.modal={type:"passkey",title:"Turn on remote access on "+M(v).name,text:"This gives a shell on that computer from the browser. It skips the agent sandbox, so it asks you to sign in again. The session is recorded and the access lasts 15 minutes.",then:"term",id:v}}
  else if(a==="passkey"){var pm=S.modal;if(pm&&pm.then==="term"&&M(pm.id)){M(pm.id).termAllowed=true;addAud("remote access enabled on "+M(pm.id).name+" (passkey)");wire("browser","broker","meta","passkey check: turn on remote access for "+M(pm.id).name);wire("broker",nid(pm.id),"meta","setting changed: remote access allowed")}S.modal=null}
  else if(a==="removew"){if(!M(v)){render();return}if(S.tasks.some(function(t){return t.mid===v})){toast("This worker has tasks in the demo. Reset the demo to remove it.")}else{S.modal={type:"remove",id:v}}}
  else if(a==="removeok"){var rid=v;if(S.tasks.some(function(t){return t.mid===rid})){S.modal=null;toast("This worker has tasks in the demo");render();return}S.machines=S.machines.filter(function(mm){return mm.id!==rid});addAud("Removed a worker");S.modal=null;S.msel=null;S.wm=S.machines[0]?S.machines[0].id:null;if(S.host===rid)S.host=S.machines[0]?S.machines[0].id:null}
  else if(a==="portopen"){toast("Opens through the website in a new tab (simulated)")}
  else if(a==="ghopen"){toast("Opens GitHub in a new tab (simulated)")}
  render();
});
var gkey=0;
document.addEventListener("keydown",function(e){
  var t=e.target||{},tag=(t.tagName||"").toLowerCase();
  if(S.pal){
    if(e.key==="Escape"){S.pal=null;render();return}
    var n=palItems().length;
    if(e.key==="ArrowDown"){if(e.preventDefault)e.preventDefault();S.pal.sel=(S.pal.sel+1)%Math.max(1,n);render();return}
    if(e.key==="ArrowUp"){if(e.preventDefault)e.preventDefault();S.pal.sel=(S.pal.sel+Math.max(1,n)-1)%Math.max(1,n);render();return}
    if(e.key==="Enter"){if(e.preventDefault)e.preventDefault();var it=palItems()[Math.min(S.pal.sel,n-1)];S.pal=null;if(it)it.f();render();return}
    return;
  }
  if((e.metaKey||e.ctrlKey)&&(e.key==="k"||e.key==="K")){if(e.preventDefault)e.preventDefault();S.pal={q:"",sel:0};render();return}
  if(tag==="input"||tag==="textarea"||tag==="select"||!S.account||S.stage!=="app")return;
  if(e.key==="g"){gkey=Date.now();return}
  if(Date.now()-gkey<1200){var map={h:"home",m:"machines",s:"settings"};if(map[e.key]){nav(map[e.key]);gkey=0;render()}}
});
document.addEventListener("input",function(e){if(e.target&&e.target.id==="palin"&&S.pal){S.pal.q=e.target.value;S.pal.sel=0;render();return}if(e.target.id==="cin"){S.draft=e.target.value;S.mi=0;if(mentionOpts()||document.querySelector("#proto .mpop")){render()}}if(e.target.id==="steerin")S.steer=e.target.value});
document.addEventListener("change",function(e){
  var t=e.target;if(!t.closest||!t.closest("#proto"))return;
  if(t.id==="hostsel"){S.host=t.value;S.msgs.push({k:"event",x:"Chat now runs on "+M(S.host).name});render()}
  else if(t.dataset&&t.dataset.wm){setWinMode(t.dataset.wm);render()}
  else if(t.dataset&&t.dataset.n){S.notif[t.dataset.n]=t.checked;render()}
  else if(t.dataset&&t.dataset.pol){S.pol[t.dataset.pol]=t.checked;render()}
  else if(t.dataset&&t.dataset.wset){var m=M(S.wm);if(m){m[t.dataset.wset]=t.checked;
    if(t.dataset.wset==="termAllowed"){wire(nid(m.id),"broker","meta","setting changed: remote access "+(t.checked?"on (turned on at the worker)":"off"));addAud("remote access "+(t.checked?"on":"off")+" on "+m.name+" (at the worker)")}
    else wire(nid(m.id),"broker","meta","setting changed: "+t.dataset.wset+" "+(t.checked?"on":"off"))}render()}
});
document.addEventListener("keydown",function(e){
  if(e.target&&e.target.id==="cin"){var mo2=mentionOpts();if(mo2&&mo2.length){if(e.key==="Tab"){if(e.preventDefault)e.preventDefault();var pk2=mo2[Math.min(S.mi||0,mo2.length-1)];S.draft=S.draft.replace(/@[\w-]*$/,"@"+pk2.v+" ");S.mi=0;render();return}if(e.key==="ArrowDown"){if(e.preventDefault)e.preventDefault();S.mi=((S.mi||0)+1)%mo2.length;render();return}if(e.key==="ArrowUp"){if(e.preventDefault)e.preventDefault();S.mi=((S.mi||0)+mo2.length-1)%mo2.length;render();return}}}
  if(e.key!=="Enter")return;
  if(e.target.id==="cin"){var mo=mentionOpts();if(mo&&mo.length){e.preventDefault();var pk=mo[Math.min(S.mi||0,mo.length-1)];S.draft=S.draft.replace(/@[\w-]*$/,"@"+pk.v+" ");S.mi=0;render();return}e.preventDefault();send();render()}
  else if(e.target.id==="tin"){e.preventDefault();var m=M(S.msel);if(!m)return;var c=e.target.value.trim(),log=S.tlog[m.id];if(!log)return;log.push("$ "+c);
    if(c==="clear")S.tlog[m.id]=[];else log.push(TERM[c]!==undefined?TERM[c]:(c?"command not found in this prototype: "+c:""));
    e.target.value="";render()}
  else if(e.target.id==="cmtin"){e.preventDefault();var b=document.querySelector('#proto [data-a="cmtsend"]');if(b)b.click()}
  else if(e.target.id==="scrin"){e.preventDefault();var cx=e.target.value.trim(),ctk=T(S.ctl);if(cx&&ctk){ev(ctk,"c","You typed: "+cx);wire("browser","broker","relay","keystrokes for "+ctk.id+" (passes through, recorded)");e.target.value="";render()}}
  else if(e.target.id==="steerin"){e.preventDefault();var b2=document.querySelector('#proto [data-a="ssteer"]');if(b2)b2.click()}
});
window.__mesh={live:function(){seedLive();render()},reset:function(){init();render()},isLive:function(){return !!(S&&S.live)}};
init();
render();
})();
