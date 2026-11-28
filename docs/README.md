# Muster docs

```
docs/
├── product/        What Muster must be: the spec, the ADRs, the prototype (binding)
├── engineering/    How Muster is built now: architecture, components, flows, CI, setup
├── projects/       Work in flight, one folder per project
├── audits/         Reviews of the design or the code on one date, never edited
└── research/       Notes behind the decisions, as of their date
```

## What each folder is

Every folder answers one question, and that decides who may change a file in it and when.

| Folder | What it is | Rule |
|---|---|---|
| `product/` | **What Muster must be** | Binding. Only Decided rows of the Decisions table are settled, each with an ADR. A spec change is its own commit, plus an ADR when a decision changes |
| `engineering/` | **The system as it is now** | Always current. A change that makes a file here wrong updates it in the same commit. If the code and a file here disagree, one of them is a bug |
| `projects/<name>/` | **Work in flight** | Plans, status, spikes and benches, kept inside the project's own folder. Nothing outside the folder relies on it as a description of the running system: what ships is written into `engineering/` |
| `projects/finished/<name>/` | **What was done** | Frozen. Moving a project in is its last edit. A project is finished only once `engineering/` describes what it built |
| `audits/` | **The design or the code on one date** | Never edited after it lands, not for a typo and not for a moved link. A correction is a new dated audit that names the one it corrects |
| `research/` | **An answer to one question, as of its date** | Notes, not facts: tagged [F]/[S]/[B], verify before relying on them. A follow-up adds a new note beside the old one. A decision taken from it goes into `product/` |

## Order of authority

1. The Decisions table in [`product/spec/SPEC.md`](product/spec/SPEC.md). Only rows marked
   **Decided** are settled.
2. The prototype in [`product/prototype/`](product/prototype/) for screens, states, layout and words.
3. [`engineering/`](engineering/README.md) for how the system is built. It must match the code.
4. [`research/`](research/) and [`audits/`](audits/README.md).

If two disagree, the higher one wins; fix the lower one in the same change. Audits are the
exception: they are not edited, and a new dated audit records the correction.

## Where to start

- New to the code: [`engineering/architecture.md`](engineering/architecture.md), then
  [`engineering/contract.md`](engineering/contract.md).
- What works today: [`projects/alpha-local/status.md`](projects/alpha-local/status.md).
- Why something is the way it is: [`product/adr/`](product/adr/README.md).
- Running it against real GitHub: [`engineering/setup.md`](engineering/setup.md).
