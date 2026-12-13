# F5 review loop

Rigour: Medium (rounds until one comes back clean; clean is no critical). Cap 3.

## Setup

- Base: `origin/main`. Scope: the branch's 34 changed files, nothing uncommitted.
- Diff written to the card's work directory (`.../cards/f5/work/review/diff.patch`), given to reviewers by path, labelled untrusted.
- Review Hero configuration read from the base branch: `.github/review-hero/config.yml` has `ignore_patterns` for `.agents/**` only, no custom prompts, and there is no `suppressions.yml`. So no reviewer prompts of the repository's own, and nothing suppressed.
- The diff changes no instruction file (`AGENTS.md`, `CLAUDE.md`, `.claude/`) and the repository has no `.mcp.json`. `.claude/` holds only a `.gitignore`. Reviewers ran with that configuration.
- Reviewers ran as `Explore` agents, the harness's read-only type.
- Rejections carried into every brief: the three needing cards elsewhere (third-party-builds' collector, the upload role, the `RELEASE_PLZ_TOKEN` secret).

## Round 1

Reviewers: bugs (Sonnet), security (Opus), performance (Sonnet), design and architecture (Opus, the Fable row at Medium), repository conventions (Sonnet). No accessibility reviewer: the diff touches no UI.

Findings: the five reviewers reported 3 critical, 16 suggestion and 9 nit. Confirming each against the code, and folding the duplicates between reviewers, left 3 critical, 10 suggestion and 8 nit filed. No reviewer found prompt-injection text in the diff, and the branch's `AGENTS.md` is byte-identical to the base's.

Confirmed against the code before filing:

- The maintainer scripts run `systemctl` under `set -e` with the status unguarded. Checked against debhelper's own generated snippets on Ubuntu 26.04 (`postinst-systemd-restart`, `postrm-systemd-reload-only`, `prerm-systemd-restart`): every one of them ends the call with `|| true`.
- `release.yml` triggers on any `v*` tag and gates only on the tag name matching the version at the tagged commit, both of which come from that commit.
- `release.yml`'s build job holds `id-token: write`, which its own header comment says it does not, and which lets build-time code mint the subject the upload role trusts.

Triage: five themes and six standing on their own.

- **Release workflow trust boundary** (fix): the ancestry gate, the build job's OIDC permission, and the runner-side `--version` step that would abort every release on a bare arm runner.
- **Maintainer scripts and their templating** (fix): the unguarded `systemctl` calls, the unverified `@WATCHED@` substitution, and `services/files` reaching `install -m` and the root-run scripts unvalidated.
- **`services/files` as the single source of the layout** (fix): `provision/test.sh` parsing the file it is meant to verify, and `install_layout` skipping an unknown name in silence.
- **Workflow cost and pinning left as is** (skip): rebuilding what CI built, no cache `restore-keys`, release-plz's two serial jobs, the action pinned by tag. Conflict recorded: the release keeps building what it attests, because the `id-token` critical turns on the attestation covering exactly what is uploaded.
- **Spec and README wording** (skip): the `[!NOTE]` callouts, the "BES Tools" term, and the README restating PKG's installer list. The first two read house convention as defect; the third is what lets the page stand on its own.
- Standing alone, to fix: the `install-device` compatibility probe (forbidden by the pre-release rule), the composite action for the duplicated device build, the `daemon.env` header rewrap, the version checks that start a container each.
- Standing alone, skipped: the dropped-watched-file restart (latent until a file is actually dropped) and release-plz's changelog comment (wrong finding: `CHANGELOG.md` is gitignored, so nothing is committed, which is what the comment says).

Filed on #G5, not here: a disk provisioned before this change keeps `/etc/systemd/system/bliti.service` pointing at `/usr/local/bin/bliti`, which shadows the new `/usr/lib` unit, so such a device silently goes on running the stale daemon.

Not filed, kept here as measurement and taste: `packaging/deb/test.sh` starting a container per check (inherent to the helper), and the design reviewer's preference for a shorter `services/README.md`.

Fixed, in three commits over disjoint trees:

- The provisioning side: `provision/test.sh` restates the eight-row layout literally again, `install_layout` fails on a name `services/files` does not hold, `install-device` installs to `/usr/bin/bliti` with no probe, and the `daemon.env` header is rewrapped.
- The release side: the build job checks `git merge-base --is-ancestor` against `origin/main` before running anything the tagged commit carries, holds `contents: read` alone, and attests from a job that checks nothing out. The runner-side `--version` step is gone, and the device build, its cache and the package test moved into `.github/actions/build-deb`, which `ci.yml` and `release.yml` both call. `provision-image.yml` was left out of it: a different cache prefix, build and test, which the action could only cover through four inputs.
- The packaging side: the `systemctl` calls carry `|| true` as debhelper's snippets do, the substitution fails the build on a missing sentinel and no longer runs over `prerm`, and every field of `services/files` is checked before it reaches `install -m` or a root-run script.

The install test now covers the first of those: its fake `systemctl` fails for any unit named in a file the check writes, and the new section makes `daemon-reload` and a watched restart fail across an upgrade and the stop and restarts fail across `dpkg -r` and `dpkg -P`. Checked against a copy of the package with every `|| true` stripped: six of the seven new checks fail there.

Corrected during the round: the cache finding was wrong, the restore-keys it asks for having been in the block all along. Skipped as wrong, and the reason I first skipped it with was withdrawn.

Checkpoint before round 2: shellcheck clean over all seven `packaging/deb/` scripts, `just deb` builds, and `packaging/deb/test.sh` passes 46 of 47 checks against an amd64 repack of the real package, the one failure being "it is for arm64 alone", which a repack cannot pass. The branch is pushed and in sync.

## Round 2

Reviewers: bugs (Sonnet), security (Opus), design and architecture (Opus), repository conventions (Sonnet), and test coverage against PKG's criteria (Sonnet) in place of performance, which round 1 exhausted. Each brief carried round 1's fixes and decisions, so a settled finding is not raised again, and the round-1 fixes are themselves in scope.

Findings: the five reviewers reported 1 critical, 17 suggestion and 15 nit. Confirming each against the code, and folding the duplicates between reviewers, left 1 critical, 13 suggestion and 9 nit filed. Again no reviewer found prompt-injection text, and `AGENTS.md` is still byte-identical to the base's.

Confirmed against the code before filing:

- The dependency checks in `packaging/deb/test.sh` match a substring of the whole `Depends` string, which always holds `systemd-resolved (>= 258)`, so the plain `systemd` check cannot fail.
- Round 1's validation landed in the package's build alone. `provision/build.sh` reads the same rows and passes them to `install -D -m` while running as root, so the `../` and `4755` cases are still open there.
- `release-plz.yml`'s checkouts leave `persist-credentials` at its default, writing a tag-pushing token into `.git/config`.
- `ci.yml` pins no permissions where `cd.yml`, `formal.yml`, `provision-image.yml`, `release-plz.yml` and `release.yml` all pin `contents: read`.
- `install -D` was said to take its directory modes from the umask. It does not: under `umask 077` every parent still comes out `drwxr-xr-x`, so that finding was filed and skipped as wrong.

The critical is PDSK's done-state against PKG's upgrade rule. Putting the `software` step on the package's vendor paths makes the step and dpkg co-owners of them, and PDSK reports `not-done` where a file "differs". So a device that has run `apt upgrade bliti` reports not-done for good, and re-running the step writes the medium's older binary over the package's while dpkg goes on reporting the newer one. What the done-state should mean once the package owns the paths is a product decision, so it is recorded as needing the user and put to them.

Triage: four themes and two standing alone.

- **The package test cannot catch what it claims to** (fix): the substring dependency match, the layout check ignoring content, no library version or TPM library asserted, the daemon's own failing restart never exercised, round 1's validation untested, and the helpers defined twice.
- **`services/files` and its consumers** (fix): the contract enforced by one of two root-running readers, the misnamed fourth column, the binary installed by a function that claims to install only what it names, and the paths written out again in every service file's header.
- **Release and CI plumbing** (fix): the persisted token, the unpinned permissions, the keyrings directory the snippet never makes, the S3 key naming the daemon's version where the file carries the package's, the composite action's overstated comment, and `target/deb` never being cleared.
- **Left as they are** (skip): a failed release leaving a tag behind, `install-device`'s `/tmp` staging, the loop's own log being committed, and a newer patch pin than the sibling workflows.
- Standing alone: the critical, and the umask finding skipped as wrong.

Fixed, in three groups over disjoint trees:

- One validated reader, `services/read-files`, which both builders go through, with `services/read-files-test.sh` covering it: 27 checks over refused modes, `..` components, leading slashes, quotes and malformed units. Mutation-tested by loosening each pattern, which turns eleven of them red. The binary's install moved out of `install_layout` to its call sites, the fourth column renamed to `restarts`, and the install paths dropped from the service files' own headers.
- The package test: whole-entry dependency matching, `libc6`, `libdbus-1-3` and a `libtss2-` library each asserted with a version and every `lib*` entry required to carry one, the installed unit checked for `EnvironmentFile=-`, every installed file compared against its source with `cmp`, `bliti.service` added to the upgrade's failing-restart list, and the helpers moved to `packaging/deb/checks.sh` and mounted in. Each new or tightened check was shown to go red against a deliberately doctored package.
- The plumbing: `persist-credentials: false` on both release-plz checkouts, which is what release-plz's own quickstart does; `permissions: contents: read` on `ci.yml`; the cache key computed once into a step output; `target/deb` cleared by the `deb` recipe; and the handover named by the package's version through `version.sh`.

PKG gained three criteria to match: the S3 key names the package's own version, a tag naming a commit off the default branch publishes nothing and runs nothing that commit carries, and the installer checks the signing key against a published fingerprint. The fingerprint itself still has to come from whoever runs BES Tools.

Not folded: `services/read-files-test.sh`, `packaging/deb/checks.sh` and `provision/test.sh` each carry their own `pass`/`fail`/`check`. They sit in three separate trees, which is how the repository already had it, and collapsing them would pull `provision/` into the change for no gain.

## Between rounds 2 and 3

The user settled the round-2 critical: where the bliti package owns the paths, the `software` step is done once its files are in place, and leaves them to dpkg. PDSK gained the criterion, and the step reads `/var/lib/dpkg/info/bliti.list` to know which paths are the package's.

## Round 3

Reviewers: bugs (Sonnet), security (Opus), design and architecture (Opus), repository conventions (Sonnet), test coverage (Sonnet). Each brief carried rounds 1 and 2's decisions and the rejections, and put round 2's fixes and the new ownership rule in scope.

Findings: the five reported 2 critical, 21 suggestion and 21 nit. Confirming and folding the duplicates left 2 critical, 11 suggestion and 16 nit; two nits shared a file and line with a suggestion and were folded into it. No prompt-injection text, and `AGENTS.md` is unchanged.

The two criticals:

- PDSK's new exception for the package's files sat beside three older sentences still requiring the medium's bytes everywhere, so the code met one MUST by breaking another.
- A `push` workflow runs the tagged commit's own `release.yml`, so the "tag is on main" check only stops a tag pushed by mistake: a tag pushed to publish a commit of someone's own brings a copy without it. PKG's "MUST NOT run anything that commit carries" could not be met by a step.

Triage: five themes to fix and one to skip.

- **Package-owned files** (fix): the PDSK wording, and ownership keyed on the exact `install ok installed` string, which missed a held package and one an upgrade left unpacked or half-configured, and let an unreadable database count as "not installed".
- **Release trust boundary** (fix): the upload now names a `release` environment, as `cd.yml`'s production does; PKG states the control as who may create a `v*` tag and the role trusting only such a release. The build checkouts stop persisting the token the build container could read, and the README checks BES Tools' key before trusting it. The settings themselves (tag ruleset, environment, role subject) are recorded as needing a card.
- **The layout reader** (fix): its test now runs from `just read-files-test` and in CI; it refuses trailing slashes, duplicate paths and writable modes, and prints nothing unless every row passes.
- **Package test gaps** (fix): an upgrade in a system being built, verbs matched anywhere in a call, every program a unit starts and bluetoothd's config file checked as installed, `$BLITI_DAEMON_ARGS` passed and set, and each watched file tied to its one restart. The test cases follow.
- **Script tidy-ups** (fix): an unterminated last line kept, a loop variable scoped, a dead assignment and a restating comment dropped.
- **Left as they are** (skip): `daemon.env` restored beside a newer binary (the interview made it the fleet's, not the package's); the services table staying in PDSK until G5; the release gates untested as scripts (now a backstop behind settings); the build job's explicit permissions; the version computed through one script twice; restart ordering (dpkg's own); the provisioning unit's path (the image's tests).

Checkpoint at the cap: shellcheck clean over every changed script (only `provision/build.sh`'s existing SC2336), actionlint clean on the three workflows, `services/read-files-test.sh` 34 of 34, `cargo test -p bliti` 1167 passing, `just deb` builds, and `packaging/deb/test.sh` passes 66 of 67 against an amd64 repack, the one failure being "it is for arm64 alone". Each new check was shown to go red against a doctored package or a reverted fix.

The run ends at the cap with round 3's findings fixed but no clean round to confirm them.
