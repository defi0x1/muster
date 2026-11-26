//! Transparent smart-HTTP Git proxy (ADR-019): reads the ref commands of a push, applies the ref
//! policy (ADR-008), inspects the pack, then forwards the exact bytes upstream with the credential
//! added. Holds no repository. The only holder of GitHub tokens besides the broker's forge module.
//!
//! The broker builds a [`GitProxy`] with a [`Resolve`] closure (secret to [`Binding`]) and an
//! [`AuditHook`], and merges [`GitProxy::router`] (an `axum::Router`) into its own router. A worker
//! only ever holds the per-task secret in its remote URL `http://127.0.0.1:7777/git/{secret}/repo.git`.
//!
//! [`FakeUpstream`] serves bare repositories with `git http-backend` for tests and the fake forge;
//! [`create_bare_repo`] and [`merge_into_main`] are the repository operations the fake forge needs.

mod pack;
pub mod pkt;
mod policy;
mod proxy;
pub mod scan;
mod upstream;

pub use proxy::{
    AuditHook, Binding, Credential, CredentialError, Decision, GitProxy, Limits, ProxyError,
    PushEvent, Resolve,
};
pub use upstream::{FakeUpstream, RepoError, create_bare_repo, merge_into_main};
