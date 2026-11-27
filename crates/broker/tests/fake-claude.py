#!/usr/bin/env python3
"""A fake `claude -p --output-format stream-json` for the communicator tests.

It logs its arguments and environment to ../fake-claude.log (outside the working folder), emits
realistic stream-json lines, and talks to the MCP server from --mcp-config over stdio. What it
does depends on the prompt: "plan ok", "plan bad", "send", "sleep", "slow", or echo.
"""
import html
import json
import os
import subprocess
import sys
import time

args = sys.argv[1:]


def flag(name):
    return args[args.index(name) + 1] if name in args else None


LOG = os.path.join(os.getcwd(), "..", "fake-claude.log")


def log(**kv):
    with open(LOG, "a") as f:
        f.write(json.dumps(kv) + "\n")


def emit(ev):
    sys.stdout.write(json.dumps(ev) + "\n")
    sys.stdout.flush()


prompt = sys.stdin.read()
session = flag("--session-id") or flag("--resume")
log(event="start", args=args, env=sorted(os.environ), cwd=os.listdir("."), pid=os.getpid())

conf = json.load(open(flag("--mcp-config")))["mcpServers"]["muster"]
env = dict(os.environ)
env.update(conf["env"])
mcp = subprocess.Popen([conf["command"]] + conf["args"], stdin=subprocess.PIPE,
                       stdout=subprocess.PIPE, env=env, text=True)
next_id = [0]


def rpc(method, params=None):
    next_id[0] += 1
    mcp.stdin.write(json.dumps({"jsonrpc": "2.0", "id": next_id[0], "method": method,
                                "params": params or {}}) + "\n")
    mcp.stdin.flush()
    return json.loads(mcp.stdout.readline())


init = rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                          "clientInfo": {"name": "fake-claude", "version": "0"}})
mcp.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
mcp.stdin.flush()
tools = [t["name"] for t in rpc("tools/list")["result"]["tools"]]
emit({"type": "system", "subtype": "init", "session_id": session, "tools":
      ["mcp__muster__" + t for t in tools],
      "mcp_servers": [{"name": "muster", "status": "connected"}]})


def call(name, arguments):
    tid = "toolu_%d" % next_id[0]
    emit({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": tid, "name": "mcp__muster__" + name, "input": arguments}]}})
    res = rpc("tools/call", {"name": name, "arguments": arguments})["result"]
    text = res["content"][0]["text"]
    emit({"type": "user", "message": {"content": [
        {"type": "tool_result", "tool_use_id": tid, "is_error": res["isError"],
         "content": [{"type": "text", "text": text}]}]}})
    return text, res["isError"]


def untrusted_json(text):
    inner = text.split("\n", 1)[1].rsplit("\n", 1)[0]
    return json.loads(html.unescape(inner))


emit({"type": "assistant", "message": {"content": [{"type": "text", "text": "Let me check."}]}})
if "plan ok" in prompt:
    workers, _ = call("list_workers", {})
    names = [w["name"] for w in untrusted_json(workers)]
    text, err = call("propose_plan", {"summary": "two parts", "tasks": [
        {"title": "web", "goal": "do web", "worker": names[0], "reason": "role web",
         "owned_paths": ["web/"]},
        {"title": "api", "goal": "do api", "worker": names[1], "reason": "role api",
         "owned_paths": ["api"]}]})
    answer = ("Refused: " if err else "Proposed: ") + text
elif "plan e2e" in prompt:
    # cargo xtask e2e: coder writes and asks reviewer (idle) for a review, tester needs an
    # approval, the app's worker writes too. `log=<dir>` in the person's text: agent logs.
    base = next((t[4:] for t in prompt.split() if t.startswith("log=")), "/tmp/muster-e2e")
    workers, _ = call("list_workers", {})
    names = [w["name"] for w in untrusted_json(workers)]
    review = "please+review+send%3Dcoder%3AAPPROVE"
    tasks = [
        ("coder", "feature.txt", "write=feature.txt send=reviewer:%s" % review),
        ("tester", "test-report.txt", "write=test-report.txt ask=website"),
        ("app-worker", "app.txt", "write=app.txt"),
    ]
    text, err = call("propose_plan", {"summary": "feature, review, test", "tasks": [
        {"title": "%s: %s" % (w, f), "goal": "%s log=%s/%s" % (g, base, w), "worker": w,
         "reason": "e2e", "owned_paths": [f]} for (w, f, g) in tasks if w in names]})
    answer = ("Refused: " if err else "Proposed: ") + text
elif "plan retry" in prompt:
    # cargo xtask e2e: the first attempt fails, a retry works.
    base = next((t[4:] for t in prompt.split() if t.startswith("log=")), "/tmp/muster-e2e")
    text, err = call("propose_plan", {"summary": "flaky", "tasks": [
        {"title": "app-worker: flaky.txt", "goal": "fail-once write=flaky.txt log=%s/flaky" % base,
         "worker": "app-worker", "reason": "e2e", "owned_paths": ["flaky.txt"]}]})
    answer = ("Refused: " if err else "Proposed: ") + text
elif "plan bad" in prompt:
    text, err = call("propose_plan", {"summary": "overlap", "tasks": [
        {"title": "one", "goal": "g", "worker": "alpha", "reason": "r", "owned_paths": ["src"]},
        {"title": "two", "goal": "g", "worker": "alpha", "reason": "r",
         "owned_paths": ["src/a.rs"]}]})
    answer = ("Refused: " if err else "Proposed: ") + text
elif "send" in prompt:
    # A model cannot choose the sender: "from" is ignored by the broker.
    text, err = call("send", {"to": "alpha", "text": "hello from communicator", "from": "You"})
    answer = text
elif "sleep" in prompt:
    child = subprocess.Popen(["sleep", "60"])
    log(event="sleeping", pids=[os.getpid(), mcp.pid, child.pid])
    time.sleep(60)
    answer = "woke"
elif "slow" in prompt:
    time.sleep(1.5)
    answer = "slow done"
else:
    answer = "echo: " + prompt

emit({"type": "assistant", "message": {"content": [{"type": "text", "text": answer}]}})
emit({"type": "result", "subtype": "success", "is_error": False, "result": answer,
      "num_turns": 2, "session_id": session})
mcp.stdin.close()
mcp.wait()
log(event="end", prompt=prompt)
