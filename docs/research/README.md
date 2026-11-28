# Research

Notes behind the decisions, each as of its date. They are notes, not facts: claims are tagged
[F] (fetched from the source), [S] (search snippet) or [B] (background knowledge, not verified).
Verify a claim before relying on it. Where a note states no date, "by" marks the day it
was added to the repository. A decision taken from a note is written into
[`docs/product/`](../product/spec/SPEC.md), which wins over anything here. A follow-up is a new
note beside the old one. Several notes still use old words (Mesh, Concierge, machine).

| Note | Date | Question it answers |
|---|---|---|
| [product-map/](product-map/README.md) | 2026-11-25 to 26 | The product map: team notes, design options, the feature catalog, the landscape, borrowed ideas, the parked market work |
| [rust-agents.md](rust-agents.md) | 2026-11-26 | Crates and tools for the worker: ACP, MCP, driving Claude Code and Codex, pty, sandboxing, worktrees, credentials and the lease spike |
| [rust-transport.md](rust-transport.md) | 2026-11-26 | Transport between the broker and workers: QUIC, the TCP 443 fallback, multiplexing, TLS-inspecting proxies |
| [rust-platform.md](rust-platform.md) | 2026-11-26 | GitHub App, Git on workers, content-addressed storage, broker persistence, the web app and the worker app |
| [rust-security.md](rust-security.md) | 2026-11-26 | Vault and leases, the policy engine, the tamper-evident audit log, sandboxing agents on personal computers |
| [perf-verification.md](perf-verification.md) | 2026-11-27 | Loopback measurements of the relay, idle tunnels, terminal throughput, head-of-line blocking, JSON vs binary, reconnect |
| [bench/](bench/README.md) | 2026-11-27 | The benchmark crate behind perf-verification and its raw results |
| [perf-cross-site.md](perf-cross-site.md) | by 2026-11-27 | Proposals for workers far apart. Nothing in it is decided; SP-7 measures it |
| [benchmark.md](benchmark.md) | 2026-11-26 | How shipped multi-agent coding products present the work: patterns to copy and to avoid |
| [dev-agents.md](dev-agents.md) | by 2026-11-27 | How AI coding agents look and feel in a terminal |
| [dev-terminal.md](dev-terminal.md) | by 2026-11-27 | Developer terminal UIs: motifs, palettes, what hurts usability |
| [dev-dashboards.md](dev-dashboards.md) | 2026-11-26 | Dark developer dashboards: tokens, layouts, patterns |
| [dev-visual-system.md](dev-visual-system.md) | by 2026-11-27 | Editor and terminal palettes, fonts, icons, the `dev-native` theme |
| [design-system.md](design-system.md) | by 2026-11-27 | The design system v1: tokens, type, spacing, components, accessibility |

Reviews of the design and the prototype on one date are in [`docs/audits/`](../audits/README.md).
