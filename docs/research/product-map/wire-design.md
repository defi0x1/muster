# How a task moves, and the wire design

> Snapshot of the Agent Runner Mesh product map (team notes last updated 2026-11-25, marked superseded in part on 2026-11-27). Research, not binding: where it disagrees with `docs/product/spec/SPEC.md`, the spec wins. Source and context: [README](README.md).

## How a task moves through the mesh

Pick a scenario and step through it. Every hop goes through the broker, so each call is authorized, budgeted and logged.

## Scenarios

### Fix an iOS crash from Linux

1. Developer files task: fix crash #482. Needs xcode.
2. Broker dispatches to a Linux worker running Claude Code.
3. Agent calls call_peer(needs: xcode, simulator).
4. Policy allows the call. A peer session opens on the Mac.
5. Mac returns a failing test log and a screenshot. The Linux agent patches the code.
6. Push uses a branch-scoped token that expires in minutes.

### Read-only query inside the prod VPN

1. A test-bench agent needs a row count from a prod-shaped table.
2. It calls call_peer(vpn=prod, tool: query_readonly).
3. Policy says ask. An approval card appears on the owner's phone.
4. Owner approves. The grant expires in ten minutes and is logged.
5. The VPN worker runs one allow-listed query. It never accepted an inbound connection.
6. Result is redacted and relayed to the agent.

### Nightly cross-OS matrix

1. A schedule fires at 02:00 and a coordinator agent starts.
2. One task fans out to macOS, Windows and Linux workers.
3. Each agent fixes its own platform failures in an isolated workspace.
4. Each opens a pull request. Cross-agent review gates require a different host to verify.
5. Morning digest on the phone: three PRs, one blocked, total cost against budget.

Diagram nodes: Broker (route · gateway · audit); LLM gateway (virtual key / session); Git host (scoped tokens); Console + phone (approvals · steer); Worker · macOS (xcode simulator); Worker · Windows (dotnet signing); Worker · Linux (dev claude-code); Worker · Linux (gpu); Worker · prod VPN (vpn=prod read-only).

## Recommended wire design

**Agent ⇄ worker shim**: ACP over stdio. Claude Code via the claude-agent-acp adapter, Codex via codex-acp, OpenCode listed by the ACP registry. The shim policy-checks every file and terminal call.

**Worker ⇄ broker**: One outbound WebSocket on 443 with an HTTP/2 long-poll fallback, so no inbound ports and no VPN dependency. Frames carry session id, sequence and ack, and the broker keeps a replay buffer for reconnects. Join with a short-lived token, then mTLS or a rotating JWT.

**Agent ⇄ peer**: The broker injects an MCP server into each session with agents.list, agents.call and agents.status. A peer call opens a new ACP session on the target worker with a capped scope token, a depth limit and a budget.

**Broker ⇄ LLM**: Subscription logins stay on each worker, which runs the user's own signed-in Claude Code or Codex. A gateway with one virtual key per session is only for API-key setups, mainly for teams.

**Telemetry**: OpenTelemetry GenAI spans (invoke_agent, execute_tool, chat) with traceparent carried through ACP and MCP metadata. All GenAI attributes are still marked Development, so keep a mapping layer.
