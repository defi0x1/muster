import re
import importlib.util
_sp=importlib.util.spec_from_file_location("spec","proto2/spec.py");_m=importlib.util.module_from_spec(_sp);_sp.loader.exec_module(_m)
SPEC=_m.SPEC.replace('<section class="view" id="v-spec">','<section id="v-spec" style="display:flex;flex-direction:column;gap:28px">').replace("<!-- SPEC -->","")
base=open("proto2/base.css",encoding="utf-8").read()
base=base[base.index("*{box-sizing"):]
tok=open("proto2/tokens.tpl.css",encoding="utf-8").read().replace("@@L@@","#proto")
tok2=open("proto2/tokens.tpl.css",encoding="utf-8").read().replace("@@L@@","#specwrap")
css=tok+"\n"+tok2+"\n"+base+"\n"+open("proto2/extra.css",encoding="utf-8").read()+"\n"+open("proto2/prod.css",encoding="utf-8").read()+"\n"+open("proto2/mac.css",encoding="utf-8").read()
css=re.sub(r"/\*.*?\*/","",css,flags=re.S).replace("#app{","#proto-app{")
js=open("proto2/proto3.js",encoding="utf-8").read()
html='''<title>Mesh on a Mac</title>
<meta name="claude:viewport-fit-sides" content="cover">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap">
<style>
'''+css+'''
#devbar{position:fixed;top:0;left:0;right:0;height:34px;z-index:60;display:flex;gap:4px;align-items:center;padding:0 12px;background:#0b0c10;border-bottom:1px solid #26272e;font:500 12px 'JetBrains Mono',monospace}
#devbar b{color:#e8e9ee;margin-right:10px}
#devbar a{color:#9a9ca8;text-decoration:none;padding:4px 10px;border-radius:6px}
#devbar a.on{background:#23253a;color:#8B9BFF}
#specwrap{display:none;position:fixed;inset:34px 0 0 0;z-index:50;overflow:auto;background:var(--bg);color:var(--ink);font-family:var(--f-body)}
#specwrap .inner{max-width:1100px;margin:0 auto;padding:28px 20px 80px}
body.spec #specwrap{display:block}
body.spec #proto,body.spec .wall,body.spec .walldim{display:none}
#proto{margin-top:34px;height:calc(100vh - 34px);min-height:680px;display:flex;flex-direction:column}
#proto-app{flex:1;min-height:0}
@media(max-width:900px){#proto{height:auto;min-height:calc(100vh - 34px)}}
</style>
'''+open("proto2/wall.svg.html",encoding="utf-8").read()+'''<div class="walldim"></div>
<div id="devbar"><b>Mesh</b><a href="#prototype" id="tp">Prototype</a><a href="#live" id="tl">Live</a><a href="#spec" id="ts">Spec</a></div>
<div id="proto"><div id="proto-app"></div></div>
<div id="specwrap"><div class="inner">'''+SPEC+'''</div></div>
<script>(function(){function r(){var h=location.hash,sp=h==="#spec",lv=h==="#live";document.body.classList.toggle("spec",sp);document.getElementById("tp").className=(sp||lv)?"":"on";document.getElementById("tl").className=lv?"on":"";document.getElementById("ts").className=sp?"on":"";if(window.__mesh){if(lv&&!__mesh.isLive())__mesh.live();else if(!lv&&!sp&&__mesh.isLive())__mesh.reset()}}addEventListener("hashchange",r);r()})()</script>
<script>window.__MAC=true;</script>
<script>
'''+js+'''
</script>
<script>if(location.hash==="#live"&&window.__mesh){__mesh.live();document.getElementById("tl").className="on";document.getElementById("tp").className=""}</script>
'''
open("mac/index.html","w",encoding="utf-8").write(html)
print(len(html))
