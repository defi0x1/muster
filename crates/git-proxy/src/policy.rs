//! The ref policy checks that need only the ref commands (no pack).

use crate::pkt::PushRequest;

/// The one ref a task may push (ADR-008).
pub fn allowed_ref(task: &str) -> String {
    format!("refs/heads/muster/{task}")
}

/// A refused command list: one reason per command (`None` means "refused because another ref
/// was"), and a summary.
pub(crate) type Refusal = (Vec<Option<String>>, String);

/// Returns `None` when the commands pass.
pub(crate) fn check_commands(task: &str, req: &PushRequest) -> Option<Refusal> {
    let allowed = allowed_ref(task);
    if req.has_cap("push-options") || !req.push_options.is_empty() {
        let r = "push options are not allowed".to_string();
        return Some((vec![Some(r.clone()); req.commands.len()], r));
    }
    let mut reasons: Vec<Option<String>> = req
        .commands
        .iter()
        .map(|c| {
            if c.refname != allowed {
                if c.refname.starts_with("refs/tags/") {
                    Some(format!("tags may not be pushed; only {allowed} is allowed"))
                } else {
                    Some(format!("only {allowed} may be pushed by this task"))
                }
            } else if c.is_delete() {
                Some("deleting the branch is not allowed".into())
            } else {
                None
            }
        })
        .collect();
    // Two commands for the same allowed ref: refuse rather than reason about both.
    if reasons.len() > 1 && reasons.iter().all(Option::is_none) {
        reasons[1] = Some("one ref per push".into());
    }
    let first = reasons.iter().flatten().next()?.clone();
    Some((reasons, first))
}
