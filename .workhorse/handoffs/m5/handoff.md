# Handover: add bliti to BES Tools in third-party-builds (M5)

You are picking up card M5 from the Bliti workspace in Workhorse. The card lives in `beyondessential/bliti`, but every change it asks for is in `beyondessential/third-party-builds`, which no Workhorse workspace holds. You will make the change in a local checkout of third-party-builds and open an ordinary pull request there.

## Workhorse context

You only need a little of Workhorse for this:

- Workhorse is a spec-driven workbench. bliti's specs live in `.workhorse/specs/` in `beyondessential/bliti` and describe the system as it should be, as declarative acceptance criteria. The Workhorse manual (`workhorse.md`, available as a resource on the Workhorse MCP if you have it) covers the rest, but you shouldn't need it.
- The spec that matters here is PKG, `.workhorse/specs/package.md` in bliti. Read its "Cutting a version" and "The repository" sections, plus the "Installing, upgrading and removing" prerequisites about the BES Tools key and fingerprint.
- third-party-builds has no Workhorse specs, plan or mockups. Follow that repository's own conventions (README, contributor or agent guidance, recent commit and PR titles) for commits, PR titles and style.
- Write in Australian/NZ English.

## Card

**M5: Add bliti to the packages BES Tools collects in third-party-builds**

bliti's release workflow uploads each tagged version to `s3://bes-ops-tools/bliti/<version>/bliti-aarch64-<version>.deb`, as PKG sets out. BES Tools only collects the package directories it names, so until bliti is added nothing bliti uploads reaches `https://tools.ops.tamanu.io/apt`.

- Add `bliti` to the candidate loops in `.github/workflows/apt-repo.yml` (`for dir in caddy kopia upki bestool algae seedling`) and to `list_candidates` in `scripts/rebuild-apt-repo.sh`.
- bliti is arm64 only and depends on systemd-resolved 258 or later. It installs on Ubuntu 26.04 arm64, not on Ubuntu 24.04 or Debian 11/12. If it joins the install smoke tests, run it on the Ubuntu 26.04 arm64 one only.
- Have the collector check bliti's build provenance attestation (published by bliti's release workflow with `actions/attest-build-provenance`) before it signs the package. The upload bucket and role are shared, so without that check a package written under `bliti/` by anything else that can reach the role gets signed with the key every Iti trusts.
- Publish the signing key's fingerprint somewhere other than the key's own URL. bliti's installer instructions (`services/README.md` in bliti) ask installers to check the key against it before trusting `bes-tools.gpg.key`.

## Where to work

1. Clone or fetch `beyondessential/third-party-builds` and make a fresh branch from its default branch in a git worktree, for example `git fetch origin` then `git worktree add -b bliti-apt ../third-party-builds-m5 origin/main` (use the real default branch name). Leave the user's existing checkout alone.
2. You don't need bliti's card branch for the work itself. For reference, read bliti on its `main` branch:
   - `.github/workflows/release.yml`, which builds, attests and uploads the package
   - `.workhorse/specs/package.md` (PKG)
   - `services/README.md`, the installer instructions that point at the fingerprint

   Use `gh api` or a bliti clone; `gh api repos/beyondessential/bliti/contents/<path>?ref=main -H 'Accept: application/vnd.github.raw'` works without cloning.

## What bliti's release does

This is what the collector receives, taken from bliti's `release.yml` on `main`:

- It is triggered by pushing a tag `v<version>` on `beyondessential/bliti`. Only release-plz and admins can create those tags, and the tag must be on `main`.
- The `build` job builds the `.deb` on `ubuntu-24.04-arm` with no token-minting permissions.
- The `attest` job runs `actions/attest-build-provenance` over `target/release/bliti-aarch64-*.deb`, the exact bytes that get uploaded. The signer workflow is `beyondessential/bliti/.github/workflows/release.yml`, run from `refs/tags/v<tag-version>`.
- The `upload` job, in the `release` environment, assumes `arn:aws:iam::143295493206:role/gha-tamanu-tools-upload` (the same role bestool's releases use). It writes `s3://bes-ops-tools/bliti/<package-version>/bliti-aarch64-<package-version>.deb` with `--if-none-match '*'`, so a version is never overwritten.
- The package version is the daemon's version with a pre-release `-` written as `~` (`0.2.0~rc.1` for tag `v0.2.0-rc.1`). So the S3 directory name and the tag that attested it can differ by that one character. Keep that in mind if you derive the expected source ref from the directory name.

## Decisions and context so far

- The card can't be moved to another Workhorse workspace, because none holds third-party-builds. The user chose to do the work locally in Claude Code instead.
- Two other bliti cards cover the rest of what publishing waits on outside bliti, and are out of scope here: N5 (the upload role trusting bliti's `release` environment) and P5 (the `v*` tag ruleset, the `release` environment and `RELEASE_PLZ_TOKEN`). Don't change the IAM role or bliti's repository settings.
- No version of bliti has been released yet, so there may be nothing under `bliti/` in the bucket to test against. The collector has to cope with an empty or missing `bliti/` prefix the same way it does for the other packages.

## What to do

1. Read `.github/workflows/apt-repo.yml` and `scripts/rebuild-apt-repo.sh` in third-party-builds and work out how candidates are listed, downloaded, checked, signed and published, including how existing packages (bestool in particular, which shares the upload role) are handled.
2. Add `bliti` to the candidate loop in `apt-repo.yml` and to `list_candidates` in `rebuild-apt-repo.sh`.
3. Add an attestation check for bliti packages before anything is signed. A failed check must keep that package out of the repository (fail the run, or skip the package loudly, whichever matches how the collector already treats a bad candidate). `gh attestation verify <file> --repo beyondessential/bliti --signer-workflow beyondessential/bliti/.github/workflows/release.yml` is the likely shape; also consider pinning the source ref to a `refs/tags/v*` tag and denying self-hosted runners. Check the current `gh attestation verify` flags in its docs rather than relying on these. The job will need a token that can read attestations (`attestations: read`, or whatever `gh` needs) and `gh` installed. Don't weaken the check for other packages, and don't add one for them unless the user asks.
4. If the repository has install smoke tests, add bliti only to the Ubuntu 26.04 arm64 one, or leave it out and say why if that runner doesn't exist yet.
5. Publish the signing key's fingerprint somewhere other than `https://tools.ops.tamanu.io/apt/bes-tools.gpg.key`, for example the repository's README or another page the site serves from a different source. Choose somewhere an installer can reach independently of the key download, and tell the user where you put it. Ask the user if you aren't sure which location they'd trust. Report the fingerprint you published so the user can compare it against the live key.
6. Run whatever the repository offers to check its work (shellcheck, actionlint, a dry run of the rebuild script) and fix what it finds.
7. Commit following third-party-builds' conventions, mentioning bliti card M5, push the branch and open a pull request there. Summarise for the user what changed, what you verified, and anything you left undone.

Once the third-party-builds PR is up, tell the user so they can update M5 in Workhorse. If `services/README.md` in bliti should point at the published fingerprint's location, note that as a follow-up for bliti rather than changing bliti yourself.

## Clean up this handover

This document is a one-off briefing on bliti's `workhorse/m5` branch. Once you've read it and no longer need it, delete `.workhorse/handoffs/m5/handoff.md` from that branch and commit the deletion. In a bliti clone you would `git fetch origin`, `git worktree add ../bliti-m5 workhorse/m5`, `git pull`, `git rm .workhorse/handoffs/m5/handoff.md`, commit with a conventional message such as `docs(handoff): remove M5's handover (M5)`, and push. If you have no bliti clone, tell the user it is still there so they can remove it.
