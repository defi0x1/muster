# Spikes

Short, throwaway experiments that settle the Open rows of the spec before the build starts.
Code written here is for the experiment only. It is never moved into `crates/` as is.

Each spike has a README with the question, the experiment, and the result that would decide it.
When a spike is done: write the result into its README, change the spec row it settles, and add an ADR.

| Spike | Topic | Issue | Status |
|---|---|---|---|
| [SP-1](sp-1-lease-mechanism/README.md) | Lease mechanism | #1 | done (Claude Code on macOS; Codex not tested) |
| [SP-1b](sp-1b-lease-experiments/README.md) | Lease experiments | #2 | not started |
| [SP-2](sp-2-drive-agent/README.md) | Worker driving an agent | #3 | done (Claude Code only; Codex not tested) |
| [SP-3](sp-3-sleep-resume/README.md) | Pause and resume after sleep | #4 | not started |
| [SP-4](sp-4-relay-enrollment/README.md) | Relay and enrollment | #5 | not started |
| [SP-5](sp-5-windows-sandbox/README.md) | Sandbox on a personal machine | #6 | not started |
| [SP-6](sp-6-github-and-git-proxy/README.md) | Sign in with GitHub, App install, transparent Git proxy | none yet | local part done, GitHub part waits for the owner |
| [SP-7](sp-7-cross-site-performance/README.md) | Performance between workers in different places (not in the spec yet; was SP-6 here before the spec used that number) | #7 | not started |
