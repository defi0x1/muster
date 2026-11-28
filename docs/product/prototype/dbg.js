const fs=require("fs");
let src=fs.readFileSync(__dirname+"/proto3.js","utf8");
src=src.replace(/init\(\);\s*render\(\);\s*\}\)\(\);\s*$/,"init();render();window.__t={get S(){return S},jump:jump,SCREENS:SCREENS,render:render,init:init,ff:ff};})();");
const host={innerHTML:""};const document={addEventListener(){},querySelector:s=>s==="#proto-app"?host:null,getElementById:()=>null,activeElement:null};
const window={};new Function("document","window","setTimeout","clearTimeout",src)(document,window,(f)=>0,()=>{});
const T=window.__t;
T.SCREENS.forEach((s,i)=>{T.init();T.jump(i);const S=T.S;console.log(i,s[1],s[2],"| step",S.step,"stage",S.stage,"view",S.view,"wiz",S.wiz&&S.wiz.phase,"mode",S.mode)});
