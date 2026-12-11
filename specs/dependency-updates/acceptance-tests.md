# Acceptance tests: dependency-updates

Each item names the command or procedure that proves it and the requirement it covers.
Check an item only when the result is recorded in `handoff.md`.

## Behavior

- [ ] The file parses and names exactly the `cargo` and `github-actions` ecosystems, each with a
  `cooldown` — `python3 -c "import yaml; d = yaml.safe_load(open('.github/dependabot.yml')); print([(u['package-ecosystem'], u['cooldown']) for u in d['updates']])"` — covers: the weekly grouped pull requests and the 7/30-day cooldown
- [ ] GitHub accepts the configuration — after merge, Insights > Dependency graph > Dependabot shows
  both ecosystems with no configuration error — covers: all behavior bullets

## Invariants

- [ ] Workflow files unchanged — `git diff --exit-code origin/main -- .github/workflows`
- [ ] Every action still pinned to a 40-character SHA — `grep -h 'uses:' .github/workflows/*.yml | grep -vE '@[0-9a-f]{40}'` prints nothing
- [ ] Existing checks still pass — `npm run check`

## Preview

- Not applicable: no deployment.
