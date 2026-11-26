//! Claude Code hook events (SP-2 driver contract) to [`Step`]s. Pure functions, no I/O.

use muster_proto::api::{Step, StepKind};
use serde_json::Value;

/// Longest step text sent; keeps every frame far below `MAX_FRAME`.
pub const MAX_TEXT: usize = 2000;

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max).collect();
    t.push('…');
    t
}

pub fn event_name(v: &Value) -> &str {
    v["hook_event_name"].as_str().unwrap_or("")
}

pub fn tool_name(v: &Value) -> &str {
    v["tool_name"].as_str().unwrap_or("")
}

/// One line about what a tool does: the command, the file, or the input as JSON.
pub fn tool_summary(v: &Value) -> String {
    let input = &v["tool_input"];
    let s = [
        "command",
        "file_path",
        "notebook_path",
        "pattern",
        "url",
        "description",
    ]
    .iter()
    .find_map(|k| input[*k].as_str().map(str::to_string))
    .unwrap_or_else(|| input.to_string());
    truncate(&s, 300)
}

/// Paths a file-changing tool touches (for own sessions, F-8). Empty for other tools.
pub fn edited_paths(v: &Value) -> Vec<String> {
    match tool_name(v) {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            let input = &v["tool_input"];
            ["file_path", "notebook_path"]
                .iter()
                .filter_map(|k| input[*k].as_str().map(str::to_string))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// True when a `Stop` hook means the agent is idle: no background subagents still running.
pub fn stop_is_idle(v: &Value) -> bool {
    v["background_tasks"]
        .as_array()
        .is_none_or(|a| a.is_empty())
}

/// The steps one hook event becomes. Some events (helper subagents) become none.
pub fn to_steps(v: &Value, at_ms: u64) -> Vec<Step> {
    let step = |kind, text: String, tool: Option<String>| Step {
        kind,
        text: truncate(&text, MAX_TEXT),
        tool,
        at_ms,
    };
    let tool = || Some(tool_name(v).to_string());
    match event_name(v) {
        "SessionStart" => vec![step(
            StepKind::Notice,
            match v["model"].as_str() {
                Some(m) => format!("Agent started ({m})"),
                None => "Agent started".into(),
            },
            None,
        )],
        "UserPromptSubmit" => vec![step(
            StepKind::Prompt,
            v["prompt"].as_str().unwrap_or("").into(),
            None,
        )],
        "PreToolUse" => vec![step(StepKind::Tool, tool_summary(v), tool())],
        "PermissionRequest" => vec![step(StepKind::Permission, tool_summary(v), tool())],
        "PostToolUse" => vec![step(StepKind::ToolDone, tool_summary(v), tool())],
        "Notification" => match v["message"].as_str() {
            Some(m) if !m.is_empty() => vec![step(StepKind::Notice, m.into(), None)],
            _ => vec![],
        },
        "SubagentStart" | "SubagentStop" => {
            // claude's own prompt-suggestion helper fires these with an empty agent_type: skip.
            let ty = v["agent_type"].as_str().unwrap_or("");
            if ty.is_empty() {
                return vec![];
            }
            let what = if event_name(v) == "SubagentStart" {
                "started"
            } else {
                "done"
            };
            vec![step(
                StepKind::Notice,
                format!("Subagent {ty} {what}"),
                None,
            )]
        }
        "Stop" => {
            let mut out = Vec::new();
            if let Some(m) = v["last_assistant_message"].as_str()
                && !m.is_empty()
            {
                out.push(step(StepKind::Reply, m.into(), None));
            }
            if stop_is_idle(v) {
                out.push(step(StepKind::Done, "Turn finished".into(), None));
            }
            out
        }
        "SessionEnd" => vec![step(
            StepKind::Notice,
            format!(
                "Agent session ended ({})",
                v["reason"].as_str().unwrap_or("unknown")
            ),
            None,
        )],
        _ => vec![],
    }
}

/// The reply a `PermissionRequest` hook prints to decide.
pub fn permission_reply(allow: bool) -> String {
    let decision = if allow {
        serde_json::json!({"behavior": "allow"})
    } else {
        serde_json::json!({"behavior": "deny", "message": "Denied on the Muster website"})
    };
    serde_json::json!({
        "hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_driver_contract_events() {
        let pre = json!({"hook_event_name":"PreToolUse","tool_name":"Bash",
            "tool_input":{"command":"ls -la"},"tool_use_id":"t1"});
        let s = to_steps(&pre, 5);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].kind, StepKind::Tool);
        assert_eq!(s[0].text, "ls -la");
        assert_eq!(s[0].tool.as_deref(), Some("Bash"));
        assert_eq!(s[0].at_ms, 5);

        let perm = json!({"hook_event_name":"PermissionRequest","tool_name":"Write",
            "tool_input":{"file_path":"/w/a.txt","content":"x"}});
        assert_eq!(to_steps(&perm, 0)[0].kind, StepKind::Permission);
        assert_eq!(to_steps(&perm, 0)[0].text, "/w/a.txt");

        let post = json!({"hook_event_name":"PostToolUse","tool_name":"Write",
            "tool_input":{"file_path":"/w/a.txt"},"tool_use_id":"t1"});
        assert_eq!(to_steps(&post, 0)[0].kind, StepKind::ToolDone);
        assert_eq!(edited_paths(&post), vec!["/w/a.txt".to_string()]);
        assert!(edited_paths(&pre).is_empty());

        let prompt = json!({"hook_event_name":"UserPromptSubmit","prompt":"fix it"});
        assert_eq!(to_steps(&prompt, 0)[0].kind, StepKind::Prompt);

        let stop = json!({"hook_event_name":"Stop","last_assistant_message":"Done.",
            "background_tasks":[]});
        let s = to_steps(&stop, 0);
        assert_eq!(
            s.iter().map(|x| x.kind).collect::<Vec<_>>(),
            vec![StepKind::Reply, StepKind::Done]
        );
        let busy = json!({"hook_event_name":"Stop","background_tasks":[{"id":"a"}]});
        assert!(!stop_is_idle(&busy));
        assert!(to_steps(&busy, 0).is_empty());

        let helper = json!({"hook_event_name":"SubagentStop","agent_type":""});
        assert!(to_steps(&helper, 0).is_empty());
        let sub = json!({"hook_event_name":"SubagentStart","agent_type":"general-purpose"});
        assert_eq!(to_steps(&sub, 0)[0].kind, StepKind::Notice);
    }

    #[test]
    fn long_text_is_truncated() {
        let v = json!({"hook_event_name":"UserPromptSubmit","prompt":"x".repeat(10_000)});
        assert!(to_steps(&v, 0)[0].text.chars().count() <= MAX_TEXT + 1);
    }

    #[test]
    fn permission_reply_shape() {
        let v: Value = serde_json::from_str(&permission_reply(true)).unwrap();
        assert_eq!(v["hookSpecificOutput"]["decision"]["behavior"], "allow");
        let v: Value = serde_json::from_str(&permission_reply(false)).unwrap();
        assert_eq!(v["hookSpecificOutput"]["decision"]["behavior"], "deny");
    }
}
