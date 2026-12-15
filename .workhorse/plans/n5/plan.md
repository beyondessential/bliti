# Let bliti's release upload through the shared upload role

The change is to `arn:aws:iam::143295493206:role/gha-tamanu-tools-upload`, made by someone with IAM access in account 143295493206. Nothing in this repository changes beyond the comment above `UPLOAD_ROLE` in `release.yml`.

## Decisions

- bliti uses the shared role, with no per-repository isolation. On one role the permissions policy cannot tell which repository assumed it, so every repository the role trusts can write every prefix it grants. Another trusted repository's release could therefore write a `bliti/` key first, and `--if-none-match '*'` would keep that object.
- The role trusts bliti's `release` environment subject alone. A `v*` tag runs the tagged commit's own workflow, so trusting tag refs would let anyone who can push a tag upload.

## Steps

- [x] Confirm card P5's `release` environment exists and allows `v*` tags only. A job naming an environment that does not exist creates it unprotected, so the trust below must not take effect before it.
- [x] Add a trust statement, or add the subject to the existing statement's list. The subject is matched exactly, never with a `repo:beyondessential/bliti:*` pattern.

  ```json
  {
    "Effect": "Allow",
    "Principal": { "Federated": "arn:aws:iam::143295493206:oidc-provider/token.actions.githubusercontent.com" },
    "Action": "sts:AssumeRoleWithWebIdentity",
    "Condition": {
      "StringEquals": {
        "token.actions.githubusercontent.com:aud": "sts.amazonaws.com",
        "token.actions.githubusercontent.com:sub": "repo:beyondessential@37430618/bliti@1373408996:environment:release"
      }
    }
  }
  ```

  bliti has GitHub's immutable OIDC subject claims turned on, so the subject it presents carries ids rather than names: `GET /repos/beyondessential/bliti/actions/oidc/customization/sub` reports `use_immutable_subject: true` and the prefix `repo:beyondessential@37430618/bliti@1373408996`. The ids are the organisation's and the repository's, and they do not change when either is renamed. The other repositories on this role still present name-only subjects, so their entries read differently.

- [x] Make sure the role's permissions allow `s3:PutObject` on `arn:aws:s3:::bes-ops-tools/bliti/*`. If they already grant the whole bucket, nothing needs adding. If the bucket uses SSE-KMS, add `kms:GenerateDataKey` on its key.
- [ ] Re-run the failed upload job of the v0.1.0 release (run 49459740592), which is card P5's end-to-end release test case. Its build and attestation already passed; only the upload failed, at `configure-aws-credentials`.
