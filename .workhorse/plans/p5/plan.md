# Release settings on beyondessential/bliti

Settings a repository administrator makes on GitHub, to PKG's "Cutting a version". The only code change is `release-plz.yml`'s comment naming the token. The test cases verify each setting; the commands under each step read back what it set.

The ruleset is made in the settings page rather than with `gh api`, because the API names the admin role by a numeric ID the docs don't give, and the page picks it by name.

## Checklist

- [x] PKG states the tag, environment and release pull request controls
- [x] `release-plz.yml` names the token as an administrator's fine-grained PAT
- [x] **Tag ruleset.** Settings → Rules → Rulesets → New ruleset → New tag ruleset:
  - name `Release tags`, enforcement Active
  - bypass list: Repository admin, always
  - target tags: include by pattern `v*`
  - rules: Restrict creations, Restrict updates, Restrict deletions; nothing else
  - check: `gh api repos/beyondessential/bliti/rulesets --jq '.[] | select(.target == "tag")'`, then `gh api repos/beyondessential/bliti/rulesets/<id>` shows the three rules and one `RepositoryRole` bypass
- [x] **Environment.** Settings → Environments → New environment `release`:
  - no required reviewers, no wait timer
  - deployment branches and tags: Selected branches and tags, adding a tag rule `v*` and no branch rule
  - check: `gh api repos/beyondessential/bliti/environments/release` shows `custom_branch_policies: true` and no protection rules beyond the branch policy; `gh api repos/beyondessential/bliti/environments/release/deployment-branch-policies` lists `v*` of type `tag` alone
- [x] **Token.** As a repository administrator, GitHub → Settings → Developer settings → Fine-grained tokens → Generate:
  - resource owner `beyondessential`, only `beyondessential/bliti`
  - repository permissions: Contents read and write, Pull requests read and write (Metadata read comes with them)
  - expiry: as long as the organisation allows; record the date wherever renewals are tracked (open: question 6)
  - an organisation owner approves it: beyondessential's Settings → Personal access tokens → Pending requests. It reaches bliti only once approved, and its creator is emailed the outcome
  - once approved, `gh secret set RELEASE_PLZ_TOKEN --repo beyondessential/bliti`, pasting the token at the prompt
  - check: `gh secret list --repo beyondessential/bliti` lists it
- [x] Bump the daemon to 0.1.0 for the first release: release-plz treats a package with no `v*` tag as an initial release at the version it already has, and with the changelog out of the tree it has nothing to commit, so it opened no release pull request on the first merge
- [x] Once the bump merges, an administrator tags the merge commit on `main`: `git tag v0.1.0 <sha> && git push origin v0.1.0`. From that tag on, release-plz opens release pull requests for later changes
- [x] Correct the upload role's trust: the first release (run 49459740592) built and attested, then could not assume the role. bliti's repository uses GitHub's immutable subject claims, so its release environment presents `repo:beyondessential@37430618/bliti@1373408996:environment:release`, not the name-only subject the role lists. Replace that entry, then re-run the failed job
- [ ] Run the test cases

## Open

- Who renews the token before it expires, and where that is tracked.

## Read back on 2026-12-15

From the public API, without signing in:

- Ruleset `Release tags` is active on tags, including `refs/tags/v*`, with creation, update and deletion restricted. Its bypass list is shown only to administrators; Rohan confirmed it holds the admin role.
- Environment `release` has the tag rule `v*` alone and no protection rule beyond it.
- `main`'s ruleset requires a pull request with no approving reviews, and `Tests pass`. A release pull request authored by the token's owner can be merged once CI passes, and it gets CI only through the token.
- The secret cannot be read without signing in; Rohan confirmed the token is approved and set. Release-plz has run once, before these settings, and opened no release pull request; nothing since has exercised the token.

## Against bestool

bestool releases with no one stepping in: its release-plz releases any version crates.io lacks on every push to `main` (`release_always` left at true), and auto-merges its release pull request unless it carries `release-hold`. bliti keeps `release_always = false`, so only a merged release pull request publishes and a version bumped by hand does not, and its release pull requests are merged by hand, so someone decides when a version reaches every Iti. The cost is the first version, tagged by hand once.
