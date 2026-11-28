# F03 Approval

When the agent wants a tool its permission rules do not allow, Claude Code runs the
`PermissionRequest` hook. The worker holds the hook's answer and asks the broker, which shows
the approval under Needs you. The person answers on the website or in the worker's tab, in
Claude Code's own dialog. Whichever answers first wins, and the other side is told.

**Starts when:** the agent calls a tool that the session's settings neither allow nor deny.
The rules come from `permissions` in `crates/worker/src/session.rs`: `acceptEdits`, a short list
of exact read-only git commands and the Read, Glob and Grep tools, and deny rules for `gh`,
`git push`, `git remote`, `git config`, dangerous git options and credential folders.

```mermaid
sequenceDiagram
    participant A as Agent (claude)
    participant H as muster hook
    participant S as Worker session actor
    participant Rel as Broker relay
    participant B as Browser
    A->>H: PermissionRequest event (stdin)
    H->>S: one JSON line on the session socket, with the token
    S->>Rel: PermissionAsk {approval, tool, summary}
    Rel-->>B: Live::Approval (Open), task Needs you
    alt answered on the website
        B->>Rel: POST /api/approvals/{id} {allow}
        Rel->>S: Decide {approval, allow}
        S->>H: permission_reply(allow)
        H->>A: decision on stdout
    else answered in the tab
        A-->>S: PostToolUse, or a rejection in the transcript
        S->>H: empty reply
        S->>Rel: PermissionAnsweredInTab {approval, allowed}
        Rel-->>B: Live::Approval (closed in tab)
    end
```

## Steps

1. Claude Code runs `muster hook --sock <sock>` (`hook_main`, `crates/worker/src/hook.rs`). It
   adds `$MUSTER_HOOK_TOKEN` to the event, sends one line to the session socket, and waits for
   the reply. Any error prints nothing, so the agent's own flow goes on.
2. `serve_hooks` in `crates/worker/src/session.rs` refuses a connection without the session's
   token, then hands the event to the actor (`Ev::Hook`).
3. `Actor::on_hook`, `PermissionRequest`: it matches the last `PreToolUse` with the same tool and
   input to get the `tool_use_id`, makes an approval id `a-<hex>`, sends the steps, and, if the
   session is known to the broker, sends `PermissionAsk` and keeps the hook's reply channel in
   `approvals`. The tab line shows "needs you".
4. The broker's `handle_frame` (`crates/broker/src/relay.rs`) refuses a reused approval id. It
   stores an Open `Approval`, sets the session and task Needs you (`set_live_status` leaves a
   paused or ended task alone), and publishes `Live::Approval`. The website lists it with
   Approve and Deny (`web/src/ui/Chat.tsx`), on Home and under the task.
5. **Website first.** `POST /api/approvals/{id}` with `{allow}` runs `approval_decide` in
   `crates/broker/src/api.rs`. It sets the approval Approved or Denied with `decided_in`
   `website`, sets the session and task Working, and sends `Decide` to the worker.
   `Cmd::Decide` sends `events::permission_reply(allow)` to the held hook, which prints it, and
   Claude Code closes its dialog and goes on.
6. **Tab first.** The person answers the dialog in the pty. The actor sees it as a `PostToolUse`
   with the same `tool_use_id` (allowed), a transcript line with `toolDenialKind: "user-rejected"`
   for that id (denied, `tail_transcript`, read every 300 ms while an approval is open), or a new
   `UserPromptSubmit` (denied). `answered_in_tab` releases the hook with an empty reply and sends
   `PermissionAnsweredInTab`. The broker closes the approval with `decided_in` `tab`.
7. While an approval is open, messages for the session are held, so typed text cannot answer the
   dialog. `release_held` types them once no approval is open (F04).

## Audit

- `approval.ask` (actor the worker id, detail `task=<id> approvals=<count>`, or `own`).
- `approval.allow`, `approval.deny` (actor `You`).
- `approval.answered_in_tab` (actor the worker id).
- `approval.late_answer`, rule `approval.first-answer-wins`: the other side had already answered.
- `approval.refused`, rule `task.ended`: a decision on a task that has ended.
- `session.end` carries `approvals=<count>`, so the number asked per task can be tuned.

## Failure cases

- The website answers after the tab: 409 "Already answered", and the website shows the state the
  tab set.
- The tab answers after the website: the worker has already released the hook, so nothing is
  sent. If both answer at almost the same time, the tab's `PermissionAnsweredInTab` reaches a
  closed approval and is recorded as `approval.late_answer`.
- A decision for an ended task: 409 "The task has ended".
- A decision that reaches the worker after the session ended: "late or unknown decision ignored"
  in the worker log.
- An own session not yet known to the broker: the hook gets an empty reply at once and only the
  tab's dialog can answer (F08).

## Differs from the spec

- Spec step 1: "something the policy does not allow". Built: Claude Code's permission rules in the
  session's settings file decide; the broker's policy (`crates/broker/src/policy.rs`) has no
  rule for tools.
- Spec step 2: Needs you on the phone. Built: the website and the tab only.
- The passkey for approvals (Recommended row) is not built.
- The Approval record keeps `decided_in` (`website` or `tab`), not who decided or when.
- `approval_decide` sets the task Working with `set_task_status`, so deciding an approval on a
  task the person paused shows it Working while its agent is still stopped (F06).

## Tests

- `crates/broker/tests/api.rs`: `website_decision_after_the_tab_answered_is_409`,
  `tab_answer_after_the_website_decided_is_ignored`,
  `approvals_asked_are_counted_per_task_in_the_audit`.
- `crates/worker/tests/worker.rs`: `website_approval_events_commit_and_push`,
  `approval_answered_in_tab_and_late_website_decision_ignored`.
- `crates/worker/tests/review.rs`: `a_peer_message_answers_an_open_permission_dialog`,
  `transcript_text_cancels_a_website_approval`, `any_local_process_can_speak_as_a_session`
  (the hook socket token).
- `cargo xtask e2e` step 7: a fake agent asks through the hook and the website approves.
