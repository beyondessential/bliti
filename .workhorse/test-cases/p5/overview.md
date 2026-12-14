# Release settings on beyondessential/bliti

Repository settings an administrator makes, verified on GitHub. The first end-to-end release also needs card N5's trust policy on the upload role, without which the upload job fails at its credentials step.

## Tag ruleset on `v*`

- [ ] A tag ruleset is active, targeting `refs/tags/v*`, restricting creations, updates and deletions, with the repository admin role as its only bypass (verifies spec: PKG)
- [ ] A collaborator with write access but not admin pushes a tag `v0.0.0-ruleset-check`: the push is refused (verifies spec: PKG)
- [ ] The same collaborator force-pushes an existing `v*` tag to another commit, and deletes one: both are refused (verifies spec: PKG)
- [ ] An administrator pushes `v0.0.0-ruleset-check`, then deletes it: both succeed, and the Release run the tag starts fails at its version check, publishing nothing (verifies spec: PKG)

## Environment `release`

- [ ] The environment `release` exists with deployment branches and tags set to selected ones, holding the tag rule `v*` and no branch rule (verifies spec: PKG)
- [ ] It has no required reviewers and no wait timer
- [ ] A job naming `environment: release` run from a branch other than a `v*` tag is refused by the environment, so never reaches its steps (verifies spec: PKG)

## Secret `RELEASE_PLZ_TOKEN`

- [ ] The repository secret `RELEASE_PLZ_TOKEN` is a fine-grained PAT owned by a repository administrator, with resource owner `beyondessential`, access to `beyondessential/bliti` alone, and contents and pull requests read and write
- [ ] An organisation owner has approved the token: it shows under beyondessential's Settings → Personal access tokens → Active tokens, not Pending requests
- [ ] A push to `main` runs Release-plz and opens or updates the release pull request, authored by the token's owner (verifies spec: PKG)
- [ ] The release pull request runs CI, and Tests pass reports on it (verifies spec: PKG)

## End to end

- [ ] Merging the release pull request makes Release-plz create `v<version>` on the merged commit, and that tag starts Release (verifies spec: PKG)
- [ ] Release's upload job runs as a deployment to `release`, and the version lands at `s3://bes-ops-tools/bliti/<version>/bliti-aarch64-<version>.deb` (verifies spec: PKG)
