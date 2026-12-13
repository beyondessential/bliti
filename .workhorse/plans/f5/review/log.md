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

Findings: pending.
