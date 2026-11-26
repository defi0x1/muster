//! The login a session's agent uses (ADR-026), from the broker's StartSession.
//!
//! - Own: no lease; the agent uses this computer's login, nothing is added to its environment.
//! - Proxy: `ANTHROPIC_BASE_URL` = the broker's credential proxy, `ANTHROPIC_AUTH_TOKEN` = the
//!   per-session bearer (what SP-1 proved). The real token never reaches this computer.
//! - Env (fallback): `CLAUDE_CODE_OAUTH_TOKEN` = the broker's token. Never a refresh token.
//!
//! A lent login always gets `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` (no traffic around the
//! proxy) and its own `CLAUDE_CONFIG_DIR`, so the computer's own login is never picked up.

use std::path::Path;

use muster_proto::worker::{Secret, StartSession};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Login {
    #[default]
    Own,
    Proxy {
        base_url: String,
        bearer: Secret,
    },
    Env(Secret),
}

impl Login {
    pub fn from_start(s: &StartSession) -> Self {
        match (&s.lease, &s.lease_env) {
            (Some(l), _) => Self::Proxy {
                base_url: l.base_url.clone(),
                bearer: l.bearer.clone(),
            },
            (None, Some(t)) => Self::Env(t.clone()),
            (None, None) => Self::Own,
        }
    }

    pub fn lent(&self) -> bool {
        *self != Self::Own
    }

    /// What this login adds to the agent's environment. `config_dir` is the session's own
    /// Claude config folder (see [`prepare_config_dir`]).
    pub fn env(&self, config_dir: &Path) -> Vec<(String, String)> {
        let mut env = match self {
            Self::Own => return Vec::new(),
            Self::Proxy { base_url, bearer } => vec![
                ("ANTHROPIC_BASE_URL".to_string(), base_url.clone()),
                ("ANTHROPIC_AUTH_TOKEN".to_string(), bearer.0.clone()),
            ],
            Self::Env(token) => vec![("CLAUDE_CODE_OAUTH_TOKEN".to_string(), token.0.clone())],
        };
        env.push((
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(),
            "1".into(),
        ));
        env.push((
            "CLAUDE_CONFIG_DIR".into(),
            config_dir.to_string_lossy().into_owned(),
        ));
        env
    }
}

/// A fresh, private Claude config folder for one session: no login in it. The only file is
/// `.claude.json` saying onboarding is done, so the agent does not stop at the first-run screens.
pub fn prepare_config_dir(dir: &Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join(".claude.json"))?;
    f.write_all(br#"{"hasCompletedOnboarding": true}"#)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use muster_proto::worker::Lease;
    use muster_proto::{SessionId, TaskId};

    fn start(lease: Option<Lease>, lease_env: Option<Secret>) -> StartSession {
        StartSession {
            session: SessionId("s-1".into()),
            task: TaskId("t-1".into()),
            parent: None,
            title: "x".into(),
            prompt: "p".into(),
            git_url: "u".into(),
            base: "main".into(),
            owned_paths: vec![],
            lease,
            lease_env,
        }
    }

    fn get<'a>(env: &'a [(String, String)], k: &str) -> Option<&'a str> {
        env.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn own_login_adds_nothing() {
        let l = Login::from_start(&start(None, None));
        assert_eq!(l, Login::Own);
        assert!(l.env(Path::new("/c")).is_empty());
    }

    #[test]
    fn proxy_lease_env_has_base_url_bearer_and_no_real_token() {
        let l = Login::from_start(&start(
            Some(Lease {
                base_url: "http://127.0.0.1:7777/lease/anthropic".into(),
                bearer: Secret("muster-lease-abc".into()),
            }),
            None,
        ));
        let env = l.env(Path::new("/w/.muster/sessions/s-1/claude"));
        assert_eq!(
            get(&env, "ANTHROPIC_BASE_URL"),
            Some("http://127.0.0.1:7777/lease/anthropic")
        );
        assert_eq!(get(&env, "ANTHROPIC_AUTH_TOKEN"), Some("muster-lease-abc"));
        assert_eq!(
            get(&env, "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"),
            Some("1")
        );
        assert_eq!(
            get(&env, "CLAUDE_CONFIG_DIR"),
            Some("/w/.muster/sessions/s-1/claude")
        );
        for k in ["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY"] {
            assert!(get(&env, k).is_none(), "{k}");
        }
        assert_eq!(env.len(), 4);
    }

    #[test]
    fn env_lease_has_the_oauth_token_and_no_refresh_token() {
        let l = Login::from_start(&start(None, Some(Secret("sk-ant-oat01-x".into()))));
        let env = l.env(Path::new("/c"));
        assert_eq!(get(&env, "CLAUDE_CODE_OAUTH_TOKEN"), Some("sk-ant-oat01-x"));
        assert_eq!(
            get(&env, "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"),
            Some("1")
        );
        assert_eq!(get(&env, "CLAUDE_CONFIG_DIR"), Some("/c"));
        assert!(env.iter().all(|(k, _)| !k.contains("REFRESH")));
        assert!(get(&env, "ANTHROPIC_BASE_URL").is_none());
        assert_eq!(env.len(), 3);
    }

    #[test]
    fn config_dir_is_fresh_private_and_has_no_login() {
        let dir = std::env::temp_dir().join(format!("muster-cfg-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".credentials.json"), "old").unwrap();
        prepare_config_dir(&dir).unwrap();
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [".claude.json"]);
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
