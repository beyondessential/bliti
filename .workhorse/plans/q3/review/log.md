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

### All six reviewers in

Security and architecture both ran as `Explore` agents too. The architecture agent had no write tool, so its report came back inline rather than to a file; it is reproduced in the round's findings below.

Three reviewers independently found the same critical (the held slot), and three the same fail-open on an unreadable setting.

Confirmed the stale-`offAir_` mechanism with a throwaway probe that emits the batch and the `going-away` in one tick: it reproduces the CI failure every time. The probe was deleted after use. In production a `reboot` is always operator-initiated, so the ordering is not reachable there; the defect was in the test, which did not wait for the render it depended on.

Log-only, not filed (taste and measurement, not defects to handle):

- The reviewers ran under this worktree's own configuration. There is no `.mcp.json`, `.claude/` holds only a `.gitignore`, and the diff changes neither, so nothing on the branch addressed them.

### Round 1 triage and fixes

Filed 19, after dropping one that did not hold. Two critical, nine suggestions, seven nits, plus the spec-rationale finding skipped as wrong.

Fixed (13): the held going-away slot, the fail-open setting, the fail-open window clock, the implicit file permissions, the polled USER button, the raw I/O error in a refusal, the `Store` split, the duplicated off-air test and act table, the stale `offAir_`, the unannounced notice, the unknown act's wording, unmerged imports, the CTL sentence's RFC keyword, the temp directories, the ragged comment.

Skipped (3): the spec-rationale finding as wrong, with the 47-spec count as the reason; the oversized test file as pre-existing; the blocking state writes as rare enough by the reviewer's own reckoning.

Needs you (1): the Status screen opening a Bluetooth stream for every device. Fixing it needs STAT narrowed, which is a change to what the card builds to.

Needs a card (2): the app-wide accessibility pass over confirmations and transient messages, and folding the three near-identical tile reveals into one shared component.

Found while fixing, filed under round 2: `power::serve` had the same stranded-slot defect as the Bluetooth stream. Confirmed, and fixed with the guard round 1 built.

Verified rather than taken on trust:

- The stale-`offAir_` regression test was run against the pre-fix `App.jsx` and fails there, so it catches what it claims.
- The `power::serve` test failed before its fix, per the fixer, and the whole suite was rerun after.

Still as it was, and said in the report: the off-air notice keeps its `aria-label`, so the region landmark the reviewer objected to remains. The announced sentence now trails ("Bluetooth is off. The Iti goes off the air") because the countdown is held out of the live region.

Checkpoint: `cargo fmt --check` clean; workspace tests 1181 + 249 + 33 passing with only the known root-filesystem failure; clippy clean bar two pre-existing deprecations; Playwright 741 passing.
