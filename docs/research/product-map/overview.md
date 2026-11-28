# Overview

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

Tagline: one broker, every machine, any coding agent.

A web app that runs coding agents on your own machines. Workers on macOS, Windows and Linux join one broker through a single outbound connection. Each task runs on the machine you pick and comes back as a merge request, and agents hand work to each other through the broker.

## What the research says to build

### Own the cross-machine gap

Remote-agent tools install on one machine and drive one vendor's agent. Routing by capability (os=macos, xcode, vpn=prod) is the pain nobody else solves.

### Make humans the safety layer, not the glue

A risk-tiered approval inbox on a phone replaces the person who copies results between machines.

### Safe on your own machines

Every agent runs in a sandbox that cannot read your keys or personal files, and the broker keeps your accounts only in an encrypted vault and lends a session to a machine for one task.

## Feature pillars

Counts are from the [feature catalog](feature-catalog.md).

| Pillar | What it covers | Features | MVP |
|---|---|---|---|
| Mesh & routing | Register hosts, route by capability, keep workers healthy. | 17 | 8 |
| Agent runtime | Run any agent with the same context and durable sessions. | 6 | 4 |
| Collaboration | Agents on different hosts hand work to each other safely. | 10 | 5 |
| Git & storage | Git for code, a separate storage layer for large files, never overlapping. | 17 | 7 |
| Remote access | Shell, files and ports on any worker from the browser, with no SSH. | 8 | 0 |
| Provider connections | Connect many providers, as API keys, cloud accounts or subscriptions. | 5 | 2 |
| Security & governance | Keys, sandboxes, policy and evidence enterprises ask for. | 16 | 7 |
| Human control | Approve, steer and stop from a phone. | 7 | 2 |
| Cost & gateway | One LLM gateway with budgets and a kill switch. | 6 | 1 |
| Observability | See what every agent did across hosts. | 4 | 1 |
| Triggers & automation | Start agents from PRs, schedules and alerts. | 4 | 0 |
| Platform & admin | Identity, upgrades, packaging and offline installs. | 4 | 1 |
| Frontier | Ideas beyond the brief that widen the product. | 5 | 0 |
