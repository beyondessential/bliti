# Let bliti's release upload through the shared upload role

The change is to `arn:aws:iam::143295493206:role/gha-tamanu-tools-upload`, made by someone with IAM access in account 143295493206. Nothing in this repository changes beyond the comment above `UPLOAD_ROLE` in `release.yml`.

## Decisions

- bliti uses the shared role, with no per-repository isolation. On one role the permissions policy cannot tell which repository assumed it, so every repository the role trusts can write every prefix it grants. Another trusted repository's release could therefore write a `bliti/` key first, and `--if-none-match '*'` would keep that object.
- The role trusts bliti's `release` environment subject alone. A `v*` tag runs the tagged commit's own workflow, so trusting tag refs would let anyone who can push a tag upload.

## Steps

- [x] Confirm card P5's `release` environment exists and allows `v*` tags only. A job naming an environment that does not exist creates it unprotected, so the trust below must not take effect before it.
- [x] Add a trust statement, or add the subject to the existing statement's list. The subject is matched exactly, never with a `repo:beyondessential/bliti:*` pattern. Check it against bestool's entry in case the org has customised its OIDC subject claim.

  ```json
  {
    "Effect": "Allow",
    "Principal": { "Federated": "arn:aws:iam::143295493206:oidc-provider/token.actions.githubusercontent.com" },
    "Action": "sts:AssumeRoleWithWebIdentity",
    "Condition": {
      "StringEquals": {
        "token.actions.githubusercontent.com:aud": "sts.amazonaws.com",
        "token.actions.githubusercontent.com:sub": "repo:beyondessential/bliti:environment:release"
      }
    }
  }
  ```

- [ ] Make sure the role's permissions allow `s3:PutObject` on `arn:aws:s3:::bes-ops-tools/bliti/*`. If they already grant the whole bucket, nothing needs adding. If the bucket uses SSE-KMS, add `kms:GenerateDataKey` on its key.
- [ ] Run card P5's end-to-end release test case to confirm a release uploads.
