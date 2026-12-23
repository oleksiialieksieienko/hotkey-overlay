# hotkey-overlay

## Agent skills

### Issue tracker

Issues and specs live as local markdown files under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), recorded as a `Status:` line in each issue file. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.

### Branches

Work on `dev`; `main` only gets the pull request `dev` → `main`, and every merge is a release. Push `main` and `dev` only, never `--all`: the other local branches hold history that must not be published. See `.scratch/release-pipeline/spec.md`.
