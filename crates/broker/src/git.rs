//! The Git proxy in the broker (ADR-019): `/git/{secret}/repo.git/...`.
//!
//! Each task gets a random secret. It resolves to a [`Binding`] (the task, the forge's upstream
//! URL and credential) only while the task has not ended and its worker is connected. It dies
//! when the task ends (session over, failed, stopped, merged); the forge then revokes the task's
//! credential. Every push decision is one audit line with its rule.
//!
//! Request paths carry the secret: never add a request-tracing layer that logs URIs over these
//! routes, and never log a `git_url`.

use std::sync::{Arc, Weak};
use std::time::Duration;

use muster_git_proxy::{Binding, Decision, GitProxy, Limits, PushEvent};
use muster_proto::TaskId;
use muster_proto::api::TaskStatus;

use crate::{Broker, Shared, db, now_ms};

/// How often credentials of running tasks are refreshed before they expire.
const REFRESH_EVERY: Duration = Duration::from_secs(60);

/// A task in one of these states has ended; its secret is dead.
pub(crate) fn ended(status: TaskStatus) -> bool {
    matches!(
        status,
        TaskStatus::Merged | TaskStatus::Failed | TaskStatus::Stopped
    )
}

/// The rule that decided a push, from the proxy's reason.
fn push_rule(decision: &Decision) -> &'static str {
    let Decision::Refused(r) = decision else {
        return "git.own-branch";
    };
    let rules = [
        ("tags may not be pushed", "git.no-tags"),
        ("may be pushed by this task", "git.own-branch"),
        ("deleting the branch", "git.no-delete"),
        ("push options", "git.no-push-options"),
        ("one ref per push", "git.one-ref"),
        ("fast-forward", "git.no-force-push"),
        (".github/workflows", "git.no-workflows"),
        ("byte limit", "git.size-limit"),
        ("connection cut", "git.size-limit"),
        ("signed push", "git.no-push-cert"),
    ];
    rules
        .iter()
        .find(|(needle, _)| r.contains(needle))
        .map_or("git.push-check", |(_, rule)| rule)
}

/// Builds the proxy. Its closures hold a weak reference, so the broker can own the proxy.
pub(crate) fn proxy(
    shared: Weak<Shared>,
    tmp: std::path::PathBuf,
) -> Result<GitProxy, crate::Error> {
    let resolve_ref = shared.clone();
    let resolve = Arc::new(move |secret: &str| {
        let b = Broker(resolve_ref.upgrade()?);
        b.git_binding(secret)
    });
    let audit = Arc::new(move |e: &PushEvent| {
        if let Some(s) = shared.upgrade() {
            Broker(s).git_audit(e);
        }
    });
    Ok(GitProxy::new(resolve, audit, tmp)?)
}

impl Broker {
    /// `http://127.0.0.1:<port>/git/<secret>/repo.git`, the only Git address a worker gets.
    pub(crate) fn git_url(&self, secret: &str) -> String {
        format!("http://127.0.0.1:{}/git/{secret}/repo.git", self.port())
    }

    /// Secret to binding: an in-memory lookup, never blocks.
    fn git_binding(&self, secret: &str) -> Option<Binding> {
        let task = {
            let st = self.state();
            let tid = st.secrets.get(secret)?;
            let t = st.tasks.get(tid)?;
            if ended(t.status) || !st.conns.contains_key(t.worker.as_ref()?) {
                return None;
            }
            tid.clone()
        };
        match self.0.forge.upstream(&task) {
            Some(up) => Some(Binding {
                task: task.0,
                upstream: up.url,
                credential: up.credential,
                limits: Limits::default(),
            }),
            None => {
                // No credential yet (for example after a restart): get one for the next try.
                let b = self.clone();
                tokio::spawn(async move { b.prepare_git(&task).await });
                None
            }
        }
    }

    /// One audit line per push decision.
    fn git_audit(&self, e: &PushEvent) {
        let actor = {
            let st = self.state();
            let worker = st
                .tasks
                .get(&TaskId(e.task.clone()))
                .and_then(|t| t.worker.as_ref())
                .and_then(|w| st.workers.get(w))
                .map(|w| w.worker.name.clone());
            match worker {
                Some(w) => format!("{w}/{}", e.task),
                None => e.task.clone(),
            }
        };
        let (action, route) = match e.decision {
            Decision::Allowed => ("git.push.allowed", "passes through"),
            Decision::Refused(_) => ("git.push.refused", "kept"),
        };
        let target = if e.refs.is_empty() {
            e.task.clone()
        } else {
            e.refs.join(" ")
        };
        self.0.audit.record_now(
            &actor,
            action,
            &target,
            route,
            Some(push_rule(&e.decision)),
            now_ms(),
        );
    }

    /// Get the task's forge credential ready before the worker uses its Git address.
    pub(crate) async fn prepare_git(&self, task: &TaskId) {
        if let Err(e) = self.0.forge.prepare(task).await {
            tracing::warn!(task = %task, error = %e, "no forge credential for the task");
            self.record(
                "broker",
                "git.credential.failed",
                &task.0,
                "kept",
                Some("forge.token"),
            )
            .await;
        }
    }

    /// The task ended: its secret dies and the forge revokes its credential.
    pub(crate) async fn end_git(&self, task: &TaskId) {
        let secret = {
            let mut st = self.state();
            let s = st.task_secret.remove(task);
            if let Some(s) = &s {
                st.secrets.remove(s);
            }
            s
        };
        if let Some(s) = secret {
            self.unsave(db::SECRET, &s).await;
            self.record("broker", "git.secret.end", &task.0, "kept", None)
                .await;
        }
        self.0.forge.release(task).await;
    }

    /// Keeps the credentials of running tasks fresh. Runs until the broker stops serving.
    pub(crate) async fn refresh_git(self) {
        loop {
            tokio::time::sleep(REFRESH_EVERY).await;
            let tasks: Vec<TaskId> = {
                let st = self.state();
                st.task_secret
                    .keys()
                    .filter_map(|t| st.tasks.get(t))
                    .filter(|t| !ended(t.status))
                    .filter(|t| t.worker.as_ref().is_some_and(|w| st.conns.contains_key(w)))
                    .map(|t| t.id.clone())
                    .collect()
            };
            for t in tasks {
                self.prepare_git(&t).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_from_reasons() {
        let r = |s: &str| push_rule(&Decision::Refused(s.into()));
        assert_eq!(push_rule(&Decision::Allowed), "git.own-branch");
        assert_eq!(
            r("only refs/heads/muster/t-1 may be pushed by this task"),
            "git.own-branch"
        );
        assert_eq!(
            r("tags may not be pushed; only x is allowed"),
            "git.no-tags"
        );
        assert_eq!(
            r("changes under .github/workflows are not allowed (x)"),
            "git.no-workflows"
        );
        assert_eq!(r("something new"), "git.push-check");
    }
}
