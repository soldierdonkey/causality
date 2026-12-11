# Contributor docs

Docs for contributors and agents: how the app works and why. These are not the author guide, which is `AUTHORING.md`, planned for [M8](todo/publishing-m8-author-template.md). Rules: [AGENTS.md](../AGENTS.md). New feature docs start from [_template.md](_template.md).

- **[vision.md](vision.md):** who this is for, what success looks like, and non-goals. Read this first.
- **[architecture.md](architecture.md):** technology choices, the crates, and how data flows from Markdown to the screen.
- **[decisions.md](decisions.md):** every settled design decision, plus the questions still open.
- **[roadmap.md](roadmap.md):** milestones M0–M8 and ideas for later.
- **[feature-map.md](feature-map.md):** every file and folder in the repo, grouped by feature. Start here to find where something lives.
- **[data-map.md](data-map.md):** the content format authors write, and the files the app produces (bundle, localStorage, layout download).
- **`features/<feature-name>.md`:** one in-depth doc per feature.
- **`audits/`:** research notes not tied to one feature's doc (none yet).
- **[TODO.md](TODO.md):** open multi-step work, with the date added and progress. Each todo's plan lives in `todo/`; the workflow is in [todo/README.md](todo/README.md).

## Terms

Use these words consistently in code, docs and commits.

| Term | Meaning |
| --- | --- |
| graph | One question's content folder, `content/<graph-id>/`, and the map it produces |
| node | One event: a `.md` file, and its box on the canvas |
| edge | A directed connection between two nodes, drawn as an arrow. Its *source* is the cause and its *target* is the effect. |
| major / minor | The two node kinds ([data-map](data-map.md#node-file)) |
| category | A named color group defined in `overview.md` |
| anchor | A node's rest position on the grid ([layout](features/layout.md)) |
| whisker | The faint bar behind a node whose date is a range: `\|---[node]---\|` |
| timeline mode / free mode | Whether x means time (when at least one node has a date) or is free (when no node has one) |
| overlay | The Markdown panel that opens over the canvas ([viewer](features/viewer.md)) |
| author / reader | The person who writes a graph, and the person who explores it |

## Feature index

One row per feature. Name = doc filename = CHANGELOG and commit prefix. Paths and details are in [feature-map.md](feature-map.md).

| Feature | Doc | Main path |
| --- | --- | --- |
| real assignment | [features/assignment.md](features/assignment.md) | `content/assignment` |
| content-model | [features/content-model.md](features/content-model.md) | `crates/content-model/` |
| cli | [features/cli.md](features/cli.md) | `crates/cli/` |
| layout | [features/layout.md](features/layout.md) | `crates/layout/` |
| renderer | [features/renderer.md](features/renderer.md) | `crates/renderer/` |
| app-shell | [features/app-shell.md](features/app-shell.md) | `crates/app/` (shell modules, `landing.rs`) |
| viewer | [features/viewer.md](features/viewer.md) | `crates/app/src/overlay.rs`, `crates/app/src/dive.rs`, `crates/app/src/panel.rs`, `crates/app/src/markdown.rs` |
| navigation | [features/navigation.md](features/navigation.md) | `crates/app/src/nav.rs`, `crates/app/src/router.rs` |
| sidebar | [features/sidebar.md](features/sidebar.md) | `crates/app/src/sidebar.rs`, `crates/app/src/node_index.rs` |
| filters | [features/filters.md](features/filters.md) | `crates/app/src/filters.rs` |
| persistence | [features/persistence.md](features/persistence.md) | `crates/app/src/persistence.rs` |
| publishing | [features/publishing.md](features/publishing.md) | `.github/workflows/` |
| accessibility | [features/accessibility.md](features/accessibility.md) | `e2e/tests/accessibility.spec.ts` (and the contrast and reduced-motion work in other features) |
| testing | [features/testing.md](features/testing.md) | `content/_feature-test*/`, `e2e/` |
| agent-commands | [features/agent-commands.md](features/agent-commands.md) | `AGENTS.md`, `.claude/commands/` |

Every feature in this table has been built; each doc's Changes section records when. The sidebar, filters and routing arrived with [M6](roadmap.md).
