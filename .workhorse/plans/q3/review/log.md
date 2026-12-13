# Review loop

Rigour Medium, cap 3 rounds. Base `8873182`, the merge base with `origin/main`. The diff is 46 files, 2455 insertions.

## Setup

- No `.github/review-hero/suppressions.yml` and no custom reviewer prompts on the base; `config.yml` only ignores `.agents/**`.
- No `.mcp.json` in the worktree, and `.claude/` holds only a `.gitignore`.
- The diff changes no `CLAUDE.md`, `AGENTS.md`, `.cursorrules`, `.claude/` or `.mcp.json`, so the guidance the reviewers run under is the base's.
- The card has no rejections.

## Round 1

Reviewers: bugs (Sonnet), security (Opus), performance (Sonnet), architecture (Opus), accessibility (Sonnet), conventions (Sonnet). Each ran as an `Explore` agent, which cannot write files.

### Round 1 reports

| Reviewer | critical | suggestion | nit |
|---|---|---|---|
| Bugs | 1 | 3 | 0 |
| Performance | 0 | 1 | 1 |
| Accessibility | 2 | 2 | 1 |
| Conventions | 0 | 0 | 6 |

Confirmed against the code before triage:

- The turn-off slot is never released when the `bluetooth-accepted` answer cannot be written (`serve`, the `?` before `controller.go`). `Controller::release` is public, so the fix is local.
- `Facts::since_boot` returns 0 on a failed `/proc/uptime` read, so the window's clock fails open.
- `Bluetooth::load` treats any error reading the setting, not only `NotFound`, as Bluetooth on.
- `startGoing` coerces an unknown act to `power-off`, so it reads as "Shutting down…". The no-reconnect part of that is right; the label is not.
- The USER button is polled every 20 ms through `read_by_name`, which rescans `/dev` each time. `gpio::Edges::request` takes a line name and lets the kernel debounce, so an edge-driven watch is available.
- `role="status"` is the app's established pattern for a transient message, and the new Bluetooth notice does not use it.
- Refusal reasons rendered without a live region are pre-existing app-wide (two in `Power.jsx` on the base); only the Status one is new.
- The spec-rationale nit does not hold: every spec in the repository uses `NOTE` callouts, most with more than four.
