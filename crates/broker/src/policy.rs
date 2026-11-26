//! Plain Rust policy rules (no Cedar in Alpha). Every decision carries the id of the rule that
//! decided, which goes into the audit line.

/// Who calls the API. Set by the broker from the cookie or the bearer token, never by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    /// The signed-in person.
    Person,
    /// The communicator session (T-04): it may read and talk, never decide.
    Communicator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Read,
    Say,
    StopTask,
    ConfirmPairing,
    DecidePlan,
    DecideApproval,
    MergeTask,
    WorkerSettings,
    Control,
    /// Read or store the vault's login (`/api/vault`). The person only (T-04).
    Vault,
    /// The communicator's own tools under `/api/c/...` (list, propose a plan, send).
    CommunicatorTool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub allow: bool,
    pub rule: &'static str,
}

/// An API call. The communicator is denied by default: only reads, chat and stopping a task.
pub fn api(caller: Caller, action: Action) -> Decision {
    match (caller, action) {
        (Caller::Person, Action::CommunicatorTool) => Decision {
            allow: false,
            rule: "communicator-tools.bearer-only",
        },
        (Caller::Person, _) => Decision {
            allow: true,
            rule: "person.signed-in",
        },
        (Caller::Communicator, Action::Read | Action::Say | Action::StopTask) => Decision {
            allow: true,
            rule: "communicator.read-and-say",
        },
        (Caller::Communicator, Action::CommunicatorTool) => Decision {
            allow: true,
            rule: "communicator.tools",
        },
        (Caller::Communicator, _) => Decision {
            allow: false,
            rule: "communicator.no-decisions",
        },
    }
}

/// A call from one session to another worker, session or the communicator. All workers belong
/// to the one person in Alpha, so calls are open by default (ADR-021); the broker still sets
/// the caller and audits the call with this rule.
pub fn peer() -> Decision {
    Decision {
        allow: true,
        rule: "peer.own-workers-open",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn communicator_cannot_decide() {
        for a in [
            Action::ConfirmPairing,
            Action::DecidePlan,
            Action::DecideApproval,
            Action::MergeTask,
            Action::WorkerSettings,
            Action::Control,
            Action::Vault,
        ] {
            assert!(!api(Caller::Communicator, a).allow, "{a:?}");
            assert!(api(Caller::Person, a).allow, "{a:?}");
        }
        assert!(api(Caller::Communicator, Action::Read).allow);
        assert!(api(Caller::Communicator, Action::CommunicatorTool).allow);
        assert!(!api(Caller::Person, Action::CommunicatorTool).allow);
    }
}
