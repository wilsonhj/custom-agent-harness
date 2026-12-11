# Design: dependency-updates

## API and schema changes

- None. One new file, `.github/dependabot.yml`, read by GitHub's Dependabot service.

## Dependencies

- No new or upgraded packages in this change. Later Dependabot pull requests will propose crate and
  action updates, each reviewed on its own.
- Ecosystems: `cargo` at `/` (the workspace root, so all six member crates share one lockfile) and
  `github-actions` at `/` (Dependabot reads `.github/workflows` from there).
- Cargo: weekly; minor and patch updates grouped into one pull request; majors ignored; open pull
  requests capped at 5; `cooldown` 7 days, 30 for majors.
- Actions: weekly, one grouped pull request, `cooldown` 7 days (SemVer-level cooldown is not
  supported for actions).
- No `labels` key: Dependabot then applies its default `dependencies` label.

## Migration plan

No migration. No schema or persisted data changes.

## Rollout and rollback

- **Rollout:** Merging to `main` enables it. GitHub validates the file on the next check; errors
  appear under Insights > Dependency graph > Dependabot.
- **Rollback:** Delete `.github/dependabot.yml`, or set `open-pull-requests-limit: 0` to pause
  version updates. Open Dependabot pull requests can be closed individually.
