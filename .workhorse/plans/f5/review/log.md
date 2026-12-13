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

Findings: pending.
