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

## Round 2

Five reviewers over the new diff (round 1's fixes added about 1,040 lines), each briefed with a ledger of what round 1 settled and told to attack the fixes rather than re-report them. Performance and conventions were run as one agent with two lenses, since round 1's performance findings were nearly spent.

Round 2 earned its place: the bugs and performance reviewers independently found that round 1's own button fix introduced a critical. Moving from a 20 ms poll to a kernel line request put presses into an unbounded channel that nothing drains while Bluetooth is on, so a stale press opens a window the instant the device is taken off the air. The polled button it replaced really did drop those presses. Confirmed against the code.

The accessibility reviewer found that round 1's other fix, holding the countdown out of the live region, left the announced sentence a fragment and made it announce twice. Also confirmed.

Log-only, not filed:

- The live region is mounted already filled, which several screen reader pairings do not announce. Every `role="status"` in the app is mounted that way, in `App.jsx`, `Network.jsx`, `Setup.jsx`, `SignIn.jsx`, `Tailscale.jsx` and `Status.jsx`, so the notice follows the established pattern and changing only this one would make the app inconsistent for no gain. It also falls at the same line as the landmark nit.
- The bugs reviewer checked the two `Drop` guards hard and found them sound: `go` clears `held` before spawning so there is no double go and no spurious release, and a drop on a send error, on an early return and on cancellation each carries the act out once.

### Round 2 triage and fixes

Filed 18: two critical, ten suggestions, six nits. Both criticals, and most of the rest, were regressions from round 1.

The two areas that kept producing findings were treated as design problems rather than patched again, which is what the loop's own guard asks for:

- **The USER button.** Round 1's edge-driven replacement introduced four defects at once. Rather than four patches: `watch` no longer gates the read on state, it always consumes presses and lets `press()` do the ignoring, which makes BTC's rule true and reduces the function to four lines; `Polled` is deleted and provisioning uses the same button, since the reason for keeping two (provisioning is short-lived) turned out false; a failed thread spawn is retried; the module is hoisted to `crate::button`.
- **The going-away handoff.** I reversed my own round 1 instruction. Putting the act in `Drop` made an irreversible act the behaviour of every early return, inverted the convention `Slot` uses beside it, and still did not cover a write that never returns. Now `Drop` releases, an explicit call carries the act out, and the acceptance write is bounded, so a peer that stops reading cannot hold the slot.

Also fixed: the window's bounds no longer rest on an assumption about the unit file; `staysOff_` no longer leaks across devices; the announced notice is a whole sentence read once, with the countdown beside it as silent text.

Needs a card (1): putting the power section on the shared `useActs` hook, which needs CTL's wire types renamed across the protocol.

Spec: the device now ignores a press while going away, which BTC did not cover. The fixer raised it rather than guessing; I added the criterion in 471f33c.

Verified rather than taken on trust: the `watch` loop and the bounded write were read directly, and the notice's rendering was checked for both the announcement and the visible wording.

Checkpoint: `cargo fmt --check` clean; 1181 + 249 + 33 tests passing with only the known root-filesystem failure; clippy clean bar two pre-existing deprecations; Playwright 742 passing.

## Round 3

Two reviewers over round 2's diff: bugs on its own, and accessibility, performance and conventions as one agent with three lenses, each briefed with both ledgers and told to attack round 2's fixes.

Round 2's handoff fix had regressed again, the third round running in the same place:

- **A cancelled stream lost the act.** `decide` keeps the change before `Accepted` exists, and the acceptance write is a cancellation point. A client that disconnected mid-write dropped the future, `Accepted`'s `Drop` released the slot, and the device was left with Bluetooth kept off but no connection ended. Power acts had the same shape.
- **The two-second bound truncated frames.** `write_delimited` is three awaits (prefix, body, flush), so the timeout could cancel it mid-frame and leave a truncated frame with no answer. A kept turn-on read as a failure on a slow link.

A third critical was not a regression: the window is kept under `/run/bliti`, which is the unit's `RuntimeDirectory` with no `RuntimeDirectoryPreserve`. systemd deletes it on every stop, a restart included, so BTC's "keeps a window across a restart" has not held since the window was built.

### Round 3 triage and fixes

Filed 14: three critical, six suggestions, five nits.

The handoff was fixed a third time, but by deleting mechanism rather than picking another direction to fail in. The act is carried out before the acceptance is written, and the timeout is gone: the existing teardown unblocks a write no peer is reading. Three reviewers converged on this prescription independently. Nothing else in this area was touched, since there was no review round left to check it.

Also fixed:

- `useActs` now clears its pending ask where an acceptance is the whole answer, so the Bluetooth buttons stay enabled after a turn-on.
- The button watcher's retry backs off.
- SEC now says only that an off-air device advertises nothing.

Needs you (3):

- The window deleted on restart. Either set `RuntimeDirectoryPreserve=restart`, which also keeps the iwd and hostapd files there, or move the window to disk with the boot id beside the stamp. It needs a decision about the device's runtime layout, and hardware to check it.
- The off-air connection gate refuses the session, not the connection. That needs a behaviour change or a spec change.
- STAT, carried from round 1: the Status screen always opens a Bluetooth stream.

Needs a card (1): a value type for the open window, holding the stale-stamp and clamp rules once.

Skipped (4), as tidying that changes nothing an operator depends on:

- The countdown's wording.
- The pre-filled live region, which is the app-wide pattern.
- Doc comments restating signatures.
- Parked test threads, together with a watcher thread not restarted after a panic.

The loop ended at its cap of three rounds, with round 3 not clean.

Checkpoint, run directly because the checkpoint agent hit a spend limit:

- `cargo fmt --check` clean.
- Tests: 1185 + 249 + 33 passing, with only the known root-filesystem failure.
- clippy clean bar the two old deprecations.
- Playwright: 761 passing across both projects.

Round 3's handoff fix has had no review round of its own.
