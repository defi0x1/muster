# SP-5: Sandbox on a personal machine

**Status:** not started  
**Unblocks:** agent-sandbox + egress proxy (tool 3)  
**Sources:** `docs/research/rust-security.md` section (d)

## Question

What do the macOS sandbox, Linux (bwrap + Landlock) and WSL2 give an agent session, and what does native Windows give up? Should Windows machines run agents in WSL2 or natively?

## Experiment

1. Start from the codex-rs sandboxing crates (Apache-2.0). On each OS, run an agent session with: write access to its worktree only, network denied except through a loopback allowlist proxy.
2. Escape tests per OS: write outside the worktree, read `~/.ssh`, read another session's lease, reach a host not on the allowlist, and on WSL2 write through `/mnt/c`.
3. Native Windows: restricted token or AppContainer, ACLs on the worktree, WFP filters for network. Record what cannot be enforced.
4. Measure setup cost and start-up time per session on each OS.

## What decides it

- **WSL2 wins** if native Windows fails any escape test that WSL2 passes, and WSL2 setup is acceptable for the person.
- **Native wins** if it passes the same escape tests as macOS and Linux.
- **Fail**: any OS where the sandbox fails open silently. The worker must then refuse to run agents on that OS until fixed.
- The result settles the Open row "Windows machines: WSL2 or native".

## Result

Not run yet.
