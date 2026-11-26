# Writes hooks-settings.json: every hook event of interest runs `sp2-drive hook`,
# which forwards the stdin JSON to the worker's unix socket ($MUSTER_SOCK).
import json, os
b = os.path.join(os.path.dirname(os.path.abspath(__file__)), "target/debug/sp2-drive")
evs = ["SessionStart", "UserPromptSubmit", "PreToolUse", "PermissionRequest", "PermissionDenied",
       "PostToolUse", "PostToolUseFailure", "Notification", "SubagentStart", "SubagentStop",
       "Stop", "StopFailure", "SessionEnd"]
tool_evs = ("PreToolUse", "PermissionRequest", "PostToolUse", "PostToolUseFailure", "PermissionDenied")
h = {}
for e in evs:
    hk = {"type": "command", "command": b + " hook"}
    if e == "PermissionRequest":
        hk["timeout"] = 300  # hold the dialog open for the website
    h[e] = [{"matcher": "*", "hooks": [hk]}] if e in tool_evs else [{"hooks": [hk]}]
print(json.dumps({"hooks": h}, indent=1))
