# AGENTS.md

Rules for contributors (people and agents) working in this repo. For the project layout see [README.md](README.md).

**Start with [docs/feature-map.md](docs/feature-map.md).** It maps every file to a feature name, so use it to find what a change touches. Keep it current: when you add, move or remove files, or add a feature, update the map and the index in [docs/README.md](docs/README.md) in the same commit.

Settled design decisions are in [docs/decisions.md](docs/decisions.md). If a change would contradict one, ask first. Then update its row.

## Rules

1. **Document every feature.** Each feature gets `docs/features/<feature-name>.md`, created from [docs/_template.md](docs/_template.md). Docs cover behavior, data flow and changes, for contributors. They are not the author guide.
2. **Update docs after every change.** If you touch a feature's files, update its doc in the same commit.
3. **Map files to changes.** Each feature doc has a **Files** section that lists every relevant path, repo-relative, one per line, in backticks. Add new paths as you touch them.
4. **Keep it greppable and consistent.**
   - Use one kebab-case feature name everywhere: the doc filename, the doc title, the `docs/README.md` index row, the CHANGELOG entry, and the commit prefix.
   - Use exact names in docs (`leads_to`, `HistDate`, `cg bundle`), not paraphrases.
   - Use the terms in [docs/README.md](docs/README.md#terms) (node, edge, anchor, whisker…). Grep for old usages before renaming anything.
   - Put each fact in one place and link to it.
5. **Keep commits small.**
   - One logical change per commit.
   - Stage only the intended files (`git add <paths>`, never `git add -A`).
   - Prefix the message with the feature name, for example `layout: snap anchors to the grid on release`. For repo-wide files with no feature, use the file name: `readme:`, `agents:`.
   - Docs go in the same commit as the change they describe.
6. **Update the changelog.** For every change a reader or author would notice, add a line to the topmost (unreleased) section of [CHANGELOG.md](CHANGELOG.md) under the matching heading, starting with the feature name.
7. **Test before committing.**
   - Always run `cargo test --workspace`.
   - If you touched `content-model`, `cli`, or anything in `content/`: `cargo run -p cg -- check content/*` must report no errors.
   - If you made a change a reader would see (renderer, layout, or the app):
     - add or update coverage in `content/_feature-test/`, and in `content/_feature-test-undated/` if it concerns free mode;
     - run the e2e suite ([testing](docs/features/testing.md));
     - look at the change in `trunk serve`.
     Animation and feel can't be tested automatically, so say what you checked by hand.
   - If you touched code where speed matters (`renderer`, `layout`), check that `content/_stress/` (200 nodes) still runs at 60 fps. Record the figure in the feature doc's Changes entry.
   - If a check doesn't exist yet (for example e2e before M2), say so instead of skipping it silently.
8. **Commit once a change works.** When the checks in rule 7 pass, or the user confirms the change works, commit it without waiting to be asked. Follow rule 5. The first line of the message says what changed; the body says why, and how it was tested.
9. **The content format is a contract with non-programmer authors.**
   - New fields are optional and have defaults.
   - Never rename or remove a field without a linter message that tells authors exactly what to change.
   - Update [docs/data-map.md](docs/data-map.md), the linter ([content-model](docs/features/content-model.md)), and `content/_feature-test/` in the same commit.

## Checklist before committing

- [ ] Feature doc created or updated; its Files section is current
- [ ] `docs/README.md` index row exists
- [ ] CHANGELOG.md updated (if a reader or author would notice)
- [ ] Only the intended files staged; the commit is one logical change
- [ ] Rule 7 checks run (or it is stated which didn't apply)
- [ ] Format changes follow rule 9

## Conventions

- Commit directly to `main` unless asked otherwise. **Don't push unless the user asks**: pushing to `main` deploys the public site ([publishing](docs/features/publishing.md)).
- **All app logic is in Rust.**
  - HTML and CSS are only for the page shell, layout, and CSS transitions.
  - JavaScript and TypeScript appear only in `e2e/`.
- `content-model` and `layout` must not depend on web or WASM crates (`web-sys`, `wasm-bindgen`, `leptos`, `wgpu`), so that they test with plain `cargo test`.
- `renderer` knows nothing about Markdown or history. It draws a `Scene` that `app` builds.
- Don't edit generated files: `content/_stress/`, `crates/app/graphs/`, `dist/`, `target/`.
- **Where things go:**

  | What | Where |
  | --- | --- |
  | Parsing, validation, and position write-back for the content format | `crates/content-model/` |
  | Positions, timeline, grid, and physics | `crates/layout/` |
  | Drawing, camera, and picking | `crates/renderer/` |
  | DOM UI | `crates/app/src/<module>.rs`, one module per feature (see [feature-map](docs/feature-map.md)) |
  | Commands for authors and CI | `crates/cli/` |
  | Graphs | `content/<graph-id>/`; test graphs start with `_` |
  | End-to-end tests | `e2e/` |

- Run `cargo` and `cg` from the repo root, and `trunk` from `crates/app/`.

## Todos

The workflow is in [docs/todo/README.md](docs/todo/README.md). Milestones are todos, and their order is in [docs/roadmap.md](docs/roadmap.md).

- **When given just a todo's path** (for example `docs/todo/navigation-m5-arrows-and-fly-to.md`): first check whether the todo is fleshed out enough to complete: clear steps, decisions made, nothing left to ask. If it is, complete it. If not, run `/resolve` on it.
