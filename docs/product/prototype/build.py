import re,sys,os
sys.path.insert(0,"proto2")
mp=open("mesh/index.before-merge.html",encoding="utf-8").read()
css=open("proto2/base.css",encoding="utf-8").read()+"\n"+open("proto2/extra.css",encoding="utf-8").read()+"\n"+open("proto2/prod.css",encoding="utf-8").read()
pjs=open("proto2/proto3.js",encoding="utf-8").read()

css=re.sub(r"/\*.*?\*/","",css,flags=re.S).replace("#app{","#proto-app{")
def split_top(c):
    items=[];i=0;n=len(c)
    while i<n:
        j=c.find("{",i)
        if j<0:break
        head=c[i:j].strip();depth=1;k=j+1
        while k<n and depth:
            if c[k]=="{":depth+=1
            elif c[k]=="}":depth-=1
            k+=1
        items.append((head,c[j+1:k-1]));i=k
    return items
def scope(c):
    out=[]
    for head,body in split_top(c):
        if head.startswith("@media") or head.startswith("@container"):
            inner=scope(body)
            if inner.strip():out.append(head+"{"+inner+"}")
            continue
        keep=[]
        for s in [x.strip() for x in head.split(",")]:
            if s.startswith(":root") or s=="body" or s=="html" or s.startswith("html"):continue
            keep.append("#proto "+s)
        if keep:out.append(",".join(keep)+"{"+body+"}")
    return "\n".join(out)
scoped=scope(css)+"\n#proto{height:calc(100vh - 170px);min-height:640px}\n#proto main{padding:0}\n#proto .card h3{margin-bottom:0}\n#proto .phone{margin:0}\n#proto .phone .scr{min-height:0}\n"

ASSUME_CARD = '''<div class="card"><h3>The prototype assumes this. Please confirm or correct each item.</h3>
    <p class="muted" style="font-size:13px;margin:4px 0 8px">These are proposals shown as product behavior. They are not team decisions until you confirm them.</p>
    <ul class="muted" style="padding-left:18px;margin:0;display:flex;flex-direction:column;gap:5px">
      <li><b style="color:var(--ink)">Git host:</b> GitHub only. The team said merge request, which is GitLab's word. GitLab and other hosts are not shown.</li>
      <li><b style="color:var(--ink)">Sessions:</b> one task has one session. The chat agent is a session tied to one machine.</li>
      <li><b style="color:var(--ink)">Onboarding order:</b> passkey account, then the first machine, then exactly one repository through a GitHub App limited to mesh/* branches. The first machine hosts the chat agent automatically. The order is a proposal.</li>
      <li><b style="color:var(--ink)">Navigation:</b> five places: Home (what needs you, what is running, live map), Communicator (chat), Tasks (with Git history and Files), Machines, Settings. Diagrams, the activity log and the two-sided layout live under Settings, Advanced.</li>
      <li><b style="color:var(--ink)">Words:</b> "pull request" instead of the team's "merge request" (GitHub only), "machine" instead of worker, "task" instead of session. Every state shows an icon and a word, from six: Needs you, Failed, Working, Ready, Asleep, Offline.</li>
      <li><b style="color:var(--ink)">Choosing the machine:</b> the chat agent picks the machine for each task and says why. You can override it. This is not decided.</li>
      <li><b style="color:var(--ink)">Asleep:</b> a sleeping machine pauses its tasks and they resume when it wakes. It is not shown as a failure. Whether to pause or fail is open.</li>
      <li><b style="color:var(--ink)">Worker app:</b> a local screen (menu bar on macOS, tray on Windows, a service plus a command on Linux) and a command line. Someone at the machine can turn on the remote terminal without a passkey. From the broker it needs a passkey.</li>
      <li><b style="color:var(--ink)">Routing:</b> workers ask the chat agent first. It answers from AGENTS.md without asking you. Installing a dependency needs your approval.</li>
      <li><b style="color:var(--ink)">Removing a machine:</b> blocked while it has tasks. It revokes the certificate right away.</li>
      <li><b style="color:var(--ink)">Chat:</b> you chat with the communicator, a communicator worker, not with the website. It runs on one of your machines or on a built-in worker next to the website, and talks to the sessions on the other workers. The website only relays, keeps the vault, and checks policy.</li>
      <li><b style="color:var(--ink)">Accounts:</b> the person signs in to GitHub, Claude and Codex once on the website. The broker keeps them in an encrypted vault and lends a short lease to a machine per task. A machine stores no login. How a machine uses a lease (a short-lived credential or a proxy) needs a technical spike.</li>
      <li><b style="color:var(--ink)">Labels and policy:</b> each machine has capability labels (OS, tools, zone) and tasks say what they need. Agent calls between machines are checked by policy (read-only by default).</li>
      <li><b style="color:var(--ink)">Chat agent while its machine sleeps:</b> the history cannot be read, and you can start a new chat on another machine.</li>
      <li><b style="color:var(--ink)">Windows:</b> the prototype offers WSL2 (sandboxed, recommended) and native (unconfined). Which one is the default is OPEN, because the research disagreed.</li>
    </ul>
    <p class="muted" style="font-size:12px;margin-top:8px">Not reconciled yet: the Features tab still lists 38 MVP items, far more than the prototype shows.</p></div>
  '''

def rep(s,old,new):
    assert old in s,("missing: "+old[:70]);return s.replace(old,new,1)
mp,n1=re.subn(r"(--p-v1:#0E7C86; --p-v2:#9A5B00; --p-v3:#6B5B95;)",r"\1 --add:#E4F4E9; --del:#FBE5E5;",mp,count=1);assert n1==1
mp,n2=re.subn(r"(--p-v3:#B7A6E6; )(color-scheme:dark\}\})",r"\1--add:#15291F; --del:#331A1A; \2",mp,count=1);assert n2==1
mp,n3=re.subn(r"(--p-v3:#B7A6E6; )(color-scheme:dark\}(?!\}))",r"\1--add:#15291F; --del:#331A1A; \2",mp,count=1);assert n3==1
tok=open("proto2/tokens.tpl.css",encoding="utf-8").read().replace("@@L@@","#proto")
i=mp.index("</style>");mp=mp[:i]+"/* prototype, scoped */\n"+tok+"\n"+scoped+mp[i:]
mp=mp.replace('<style>','<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap">\n<style>',1)
mp,n4=re.subn(r'var TABS=\[.*?\];','var TABS=[["overview","Overview"],["prototype","Prototype"],["spec","Spec"],["notes","Team notes"],["options","Design options"],["mesh","Mesh"],["features","Features"],["roadmap","Roadmap"],["landscape","Landscape"],["borrowed","Borrowed ideas"],["market","Parked: market"]];',mp,count=1,flags=re.S);assert n4==1
a=mp.index("<!-- CONSOLE -->");b=mp.index("<!-- FEATURES -->")
section='''<!-- PROTOTYPE -->
<section class="view" id="v-prototype">
  <div><h2>Clickable prototype</h2>
  <p class="lede" style="margin-top:6px">Example data only. It shows both sides of the product: the broker web app and the worker app on each machine, and how they talk. Press Do it to run the thirteen demo steps from signing up to resuming after sleep, or click around freely. Use Screen map to open any screen. It shows behavior and layout. It does not prove that the technical parts work, such as driving the agents from the broker, resuming a session after sleep, or the sandbox.</p></div>
  <div id="proto"><div id="proto-app"></div></div>
</section>

'''
import spec
mp=mp[:a]+section+spec.SPEC+mp[b:]
a=mp.index("/* ---------- console ---------- */");b=mp.index("/* ---------- features ---------- */")
mp=mp[:a]+mp[b:]
mp=rep(mp,'<a href="https://claude.ai/artifact/NXYRhyLKTeJcvmMigqAdVs" target="_blank" rel="noopener">clickable prototype</a>.</p></div>','<a href="#prototype">clickable prototype</a>.</p></div>')
mp=rep(mp,'<h2>Market, pricing and go-to-market</h2>','<h2>Parked: market, pricing and go-to-market</h2>')
mp=rep(mp,'Findings from the business research track.','Parked by the team until the product shape is settled. These are findings from the business research track.')

mp=rep(mp,"and the broker never holds your model logins","and the broker keeps your accounts only in an encrypted vault and lends a session to a machine for one task")
mp=rep(mp,"Each worker already has its own logged-in agent CLI, so the broker may not need to store those logins at all","The person signs in to GitHub, Claude and Codex once on the website. The broker keeps those accounts in an encrypted vault and lends a short-lived session to a machine only while a task runs, so a worker needs no login of its own")
mp=rep(mp,"The broker stores no subscription login. API-key mode is the path for teams.","The broker keeps the sessions and the GitHub App key in an encrypted vault and lends them per task. API-key mode is the path for teams.")
mp=rep(mp,"Answered: the broker is not a language model and holds no login.","Answered: the broker is not a language model. It keeps accounts in an encrypted vault.")
mp=rep(mp,'<div class="card"><h3>Requirements from the team discussion</h3>',ASSUME_CARD+'<div class="card"><h3>Requirements from the team discussion</h3>')
mp=mp.rstrip()+"\n\n<script>\n"+pjs.strip()+"\n</script>\n"
open("merged/index.html","w",encoding="utf-8").write(mp)
for k,sc in enumerate(re.findall(r"<script>(.*?)</script>",mp,re.S)):open(f"merged/check{k}.js","w",encoding="utf-8").write(sc)
print("built",len(mp))
