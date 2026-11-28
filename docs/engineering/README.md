# Engineering

How Muster is built now. Every file here describes the code as it is: a change that makes one of
them wrong updates it in the same commit, and if the code and a file here disagree, one of them is
a bug. What Muster must be is in [`docs/product/`](../product/spec/SPEC.md), which wins over this
folder.

Start with [architecture.md](architecture.md), then [contract.md](contract.md).

| Path | What it is |
|---|---|
| [architecture.md](architecture.md) | The whole system: processes, trust boundaries, where state lives, how a task moves, the crates, and where each part of the spec's crate plan is now |
| [contract.md](contract.md) | The wire and API contract: processes, pairing, every browser route, Git, sessions and agents, the communicator, the audit log |
| [broker/](broker/README.md) | `crates/broker`: the website, relay, registry, state, audit, policy, communicator, vault and leases, forge |
| [worker/](worker/README.md) | `crates/worker`: identity, connection, sessions in a pty, hooks, peer tools, Git, the tab, `muster attach` |
| [git-proxy/](git-proxy/README.md) | `crates/git-proxy`: the smart-HTTP proxy, the ref policy, the pack scan |
| [proto/](proto/README.md) | `crates/proto`: the worker frames, the browser API types, the generated TypeScript types |
| [web/](web/README.md) | `web/`: the React SPA embedded in the broker |
| [app/](app/README.md) | `app/`: the Tauri macOS app around the website |
| [flows/](flows/README.md) | Each flow end to end as built, numbered after the spec's F-1 to F-9, plus F10 (stop and offline) |
| [ci_cd/](ci_cd/README.md) | CI jobs, boundary and lint rules, the test layers, the end-to-end run, [commit style](ci_cd/commit-style.md) |
| [setup.md](setup.md) | Connecting a real GitHub repository through a GitHub App, and the fake forge |
