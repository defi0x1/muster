#!/usr/bin/env python3
"""Fake Claude Code for the worker tests (MUSTER_AGENT_CMD). No model, no quota.

Reads the hook commands from --settings and runs them with realistic hook JSON (SP-2 contract).
The prompt (last argument) is a list of tokens that pick the behaviour:
  log=<dir>        write args.json, env.json, pid, replies.jsonl, typed.jsonl, transcript.jsonl there
  trust            show the folder-trust dialog first; needs Down then Enter (Enter alone exits)
  write=<file>     PreToolUse(Write), then (if no ask) PostToolUse, then write the file
  ask=website|tab|reject   hold a PermissionRequest; the tab answers with '1' (yes) or Esc (no)
  sleeper          start `sleep 1000` in its own process group (like Claude's Bash tool)
  stubborn         ignore SIGTERM
  mcp              start the MCP server from --mcp-config, call tools/list, send, whoami and
                   list_workers (with forged `from` and `session` arguments); log the answers to
                   mcp.jsonl
  fail-once        (needs log=) the first run exits 1 before its turn ends; later runs work
  send=<to>:<text> send a peer message with the MCP send tool (text is URL-encoded, + for space)
After the turn it sends Stop and then reads typed lines: each line is a new turn, and its
write=, send= and pushmain tokens run too (cargo xtask e2e uses this for the review flow).
"""
import json, os, select, signal, subprocess, sys, threading, time, tty, urllib.parse

args = sys.argv[1:]
settings = args[args.index("--settings") + 1]
prompt = args[-1] if args[-1] != settings else ""
opts = {}
for t in prompt.split():
    k, _, v = t.partition("=")
    opts[k] = v
log = opts.get("log")
if log:
    os.makedirs(log, exist_ok=True)
hooks = json.load(open(settings))["hooks"]
cwd = os.getcwd()
lock = threading.Lock()


def logw(name, obj):
    if log:
        with lock, open(os.path.join(log, name), "a") as f:
            f.write(json.dumps(obj) + "\n")


def out(s):
    sys.stdout.write(s.replace("\n", "\r\n"))
    sys.stdout.flush()


def put(name, text):
    """Write a whole file at once (temp file, then rename): a test never reads half of it."""
    tmp = os.path.join(log, "." + name + ".tmp")
    with open(tmp, "w") as f:
        f.write(text)
    os.replace(tmp, os.path.join(log, name))


if log:
    put("args.json", json.dumps(args))
    raw = os.path.join(os.environ.get("TMPDIR", "/tmp"), "muster-fake-env-%d" % os.getpid())
    env = {}
    if os.path.exists(raw):
        for l in open(raw).read().splitlines():
            k, _, v = l.partition("=")
            env[k] = v
        os.remove(raw)
    put("env.json", json.dumps(env))
    put("cwd", cwd)
    put("pid", str(os.getpid()))

transcript = os.path.join(log or "/tmp", "transcript.jsonl")
common = {
    "session_id": "fake-session",
    "transcript_path": transcript,
    "cwd": cwd,
    "permission_mode": "default",
}


def hook_input(ev, extra):
    d = dict(common)
    d["hook_event_name"] = ev
    d.update(extra)
    return json.dumps(d)


def run_hook(ev, extra):
    cmd = hooks[ev][0]["hooks"][0]["command"]
    p = subprocess.run(cmd, shell=True, input=hook_input(ev, extra), capture_output=True, text=True)
    logw("replies.jsonl", {"event": ev, "out": p.stdout})
    return p.stdout


def start_hook(ev, extra):
    cmd = hooks[ev][0]["hooks"][0]["command"]
    p = subprocess.Popen(cmd, shell=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    p.stdin.write(hook_input(ev, extra))
    p.stdin.close()
    return p


if "stubborn" in opts:
    signal.signal(signal.SIGTERM, signal.SIG_IGN)

tty.setraw(0)


def read_byte(timeout=None):
    r, _, _ = select.select([0], [], [], timeout)
    if not r:
        return None
    b = os.read(0, 1)
    if not b:
        sys.exit(0)
    return b


if "trust" in opts:
    out("Do you trust this folder?\n> 1. No, exit\n  2. Yes, I trust this folder\n")
    down = False
    seq = b""
    while True:
        b = read_byte()
        seq += b
        if seq.endswith(b"\x1b[B"):
            down = True
            # Redraw like claude does: the marker moves to "Yes".
            out("\x1b[2J\x1b[HDo you trust this folder?\n  1. No, exit\n\u276f 2. Yes, I trust this folder\n")
        elif b == b"\r":
            if not down:
                out("Exiting.\n")
                sys.exit(1)
            logw("events.jsonl", "trusted")
            out("\x1b[2J\x1b[H")
            break

run_hook("SessionStart", {"source": "startup", "model": "fake-model"})
if "fail-once" in opts and log and not os.path.exists(os.path.join(log, "failed-once")):
    open(os.path.join(log, "failed-once"), "w").write("1")
    out("Something went wrong.\n")
    sys.exit(1)
out("fake agent ready\n? for shortcuts\n")
if prompt:
    run_hook("UserPromptSubmit", {"prompt": prompt})

if "sleeper" in opts:
    p = subprocess.Popen(["sleep", "1000"], start_new_session=True)
    open(os.path.join(log, "sleeper.pid"), "w").write(str(p.pid))


def run_mcp():
    cfg = json.load(open(args[args.index("--mcp-config") + 1]))["mcpServers"]["muster"]
    p = subprocess.Popen([cfg["command"]] + cfg["args"], stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, text=True)
    reqs = [
        {"jsonrpc": "2.0", "id": 0, "method": "initialize",
         "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "fake", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 1, "method": "tools/list"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
         "params": {"name": "send", "arguments": {"to": "worker-2", "text": "hello peer",
                                                  "from": "evil", "session": "s-forged"}}},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call",
         "params": {"name": "whoami", "arguments": {"session": "s-forged"}}},
        {"jsonrpc": "2.0", "id": 4, "method": "tools/call",
         "params": {"name": "list_workers", "arguments": {"session": "s-forged"}}},
    ]
    for r in reqs:
        p.stdin.write(json.dumps(r) + "\n")
        p.stdin.flush()
        if "id" in r:
            logw("mcp.jsonl", json.loads(p.stdout.readline()))
    p.stdin.close()
    p.wait()


if "mcp" in opts:
    run_mcp()


def mcp_send(to, text):
    cfg = json.load(open(args[args.index("--mcp-config") + 1]))["mcpServers"]["muster"]
    p = subprocess.Popen([cfg["command"]] + cfg["args"], stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, text=True)
    reqs = [
        {"jsonrpc": "2.0", "id": 0, "method": "initialize",
         "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "fake", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
         "params": {"name": "send", "arguments": {"to": to, "text": text}}},
    ]
    for r in reqs:
        p.stdin.write(json.dumps(r) + "\n")
        p.stdin.flush()
        if "id" in r:
            answer = json.loads(p.stdout.readline())
    p.stdin.close()
    p.wait()
    logw("sent.jsonl", {"to": to, "text": text, "answer": answer})


def tokens(text):
    """send= in a prompt or a typed line."""
    for t in text.split():
        k, _, v = t.partition("=")
        if k == "send" and ":" in v:
            to, _, body = v.partition(":")
            mcp_send(to, urllib.parse.unquote_plus(body))


def do_write(name, ask, tool_use_id):
    tool_input = {"file_path": os.path.join(cwd, name), "content": "hi\n"}
    run_hook("PreToolUse", {"tool_name": "Write", "tool_input": tool_input, "tool_use_id": tool_use_id})
    allowed = True
    if ask:
        p = start_hook("PermissionRequest", {"tool_name": "Write", "tool_input": tool_input,
                                             "permission_suggestions": []})
        out("Do you want to create %s?\n> 1. Yes\n  2. No\n" % name)
        allowed = None
        while allowed is None:
            if p.poll() is not None:
                reply = p.stdout.read()
                logw("replies.jsonl", {"event": "PermissionRequest", "out": reply})
                p = None
                if reply.strip():
                    allowed = json.loads(reply)["hookSpecificOutput"]["decision"]["behavior"] == "allow"
                    break
                # No decision: the dialog stays in the tab.
                while allowed is None:
                    b = read_byte()
                    allowed = True if b == b"1" else False if b == b"\x1b" else None
                break
            b = read_byte(0.05)
            if b == b"1":
                allowed = True
            elif b == b"\x1b":
                allowed = False
        if p is not None:
            # The tab answered first; the worker releases the held hook. Log its reply.
            def finish(p=p):
                reply = p.stdout.read()
                p.wait()
                logw("replies.jsonl", {"event": "PermissionRequest", "out": reply})
            threading.Thread(target=finish, daemon=True).start()
        if allowed is False:
            with open(transcript, "a") as f:
                f.write(json.dumps({"type": "user", "message": {"role": "user", "content": [
                    {"type": "tool_result", "content": "rejected", "is_error": True,
                     "tool_use_id": tool_use_id}]},
                    "toolUseResult": "rejected", "toolDenialKind": "user-rejected"}) + "\n")
            out("Rejected.\n")
            return False
    with open(os.path.join(cwd, name), "w") as f:
        f.write("hi\n")
    run_hook("PostToolUse", {"tool_name": "Write", "tool_input": tool_input, "tool_use_id": tool_use_id,
                             "tool_response": {"success": True}, "duration_ms": 3})
    return True


tokens(prompt)
turn_ok = True
if "write" in opts:
    turn_ok = do_write(opts["write"], opts.get("ask"), "toolu_01")
if turn_ok:
    run_hook("Stop", {"last_assistant_message": "Done: " + prompt[:40], "background_tasks": [],
                      "stop_hook_active": False})

# Idle: each typed line is a new turn.
n = 1
line = b""
while True:
    b = read_byte()
    if b == b"\r":
        text = line.decode(errors="replace")
        line = b""
        logw("typed.jsonl", text)
        run_hook("UserPromptSubmit", {"prompt": text})
        n += 1
        if text.startswith("write="):
            do_write(text[6:].strip(), None, "toolu_%02d" % n)
        else:
            tokens(text)
        run_hook("Stop", {"last_assistant_message": "ok: " + text, "background_tasks": []})
    else:
        line += b
