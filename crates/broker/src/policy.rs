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
    /// Start a failed or stopped task again, as a new attempt.
    RetryTask,
    /// Pause or resume a running task.
    PauseTask,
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

/// An API call. The communicator's token works on its own tools (`/api/c/...`) only; the
/// broker also refuses it on every other route before any handler runs.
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
        (Caller::Communicator, Action::CommunicatorTool) => Decision {
            allow: true,
            rule: "communicator.tools",
        },
        (Caller::Communicator, _) => Decision {
            allow: false,
            rule: TOOLS_ONLY,
        },
    }
}

/// The rule that refuses the communicator's token outside `/api/c/...`.
pub const TOOLS_ONLY: &str = "communicator.tools-only";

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
            Action::Read,
            Action::Say,
            Action::StopTask,
            Action::RetryTask,
            Action::PauseTask,
        ] {
            assert!(!api(Caller::Communicator, a).allow, "{a:?}");
            assert!(api(Caller::Person, a).allow, "{a:?}");
        }
        assert!(api(Caller::Communicator, Action::CommunicatorTool).allow);
        assert!(!api(Caller::Person, Action::CommunicatorTool).allow);
    }
}
