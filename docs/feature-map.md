# Feature map

Every file and folder in this repo, grouped by feature. Each feature name below (kebab-case) is used for its doc (`docs/features/<feature-name>.md`), its CHANGELOG entries, and its commit prefix. See [AGENTS.md](../AGENTS.md).

Paths are repo-relative. **(planned)** marks paths that don't exist yet. Remove the mark in the commit that creates the path. For what each file *contains* and its format, see [data-map.md](data-map.md).

---

## Crates

| Feature | Path | What it does |
| --- | --- | --- |
| content-model | `crates/content-model/` | Parses and validates graph folders into `Graph`; `HistDate`; edge merging; position write-back |
| layout | `crates/layout/` | Timeline mapping, grid, auto-placement, physics, drag rules |
| renderer | `crates/renderer/` | wgpu/WebGL2 drawing of a `Scene`, camera, fly-to, picking, level of detail, title text (Canvas2D glyph atlas) |
| cli | `crates/cli/` | `cg check`, `cg bundle`, `cg apply-layout`, `cg stress` |
| app-shell | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Workspace and toolchain |

## App (`crates/app/`)

| Feature | Path | What it does |
| --- | --- | --- |
| app-shell | `crates/app/Cargo.toml`, `index.html`, `style.css`, `src/main.rs`, `src/canvas.rs` | Mount, render loop, canvas sizing, page styles |
| app-shell | `crates/app/src/load.rs`, `src/scene.rs` | Fetching the bundle and choosing the graph; building the `Scene` |
| app-shell | `crates/app/fonts/` | Source Sans 3 (regular, bold) woff2, shared by the canvas titles and the DOM |
| app-shell | `crates/app/src/tooltip.rs` | DOM tooltips over the canvas, and the pinned arrow's label |
| app-shell | `crates/app/src/ruler.rs` | Time ruler and the gridlines under it |
| app-shell | `crates/app/src/landing.rs` | Landing page: which graphs it lists, and the list |
| app-shell | `crates/app/graphs/` (generated, not tracked) | `cg bundle` output; Trunk copies it into `dist/` |
| viewer | `crates/app/src/overlay.rs`, `crates/app/src/dive.rs`, `crates/app/src/panel.rs`, `crates/app/src/markdown.rs` | Overlay panel, the dive transition and its geometry, the panel's data, Markdown rendering, links, images |
| navigation | `crates/app/src/nav.rs`, `crates/app/src/router.rs` | Arrow clicks, in-overlay links and arrow buttons, fly-to requests, URL hash routing (deep links, Back and Forward) |
| sidebar | `crates/app/src/sidebar.rs`, `crates/app/src/node_index.rs` | Thesis, essay, legend, collapsible index; the page layout beside the canvas |
| filters | `crates/app/src/filters.rs` | Filter state and greying |
| persistence | `crates/app/src/persistence.rs` | localStorage, Reset layout, Download layout |

## Content and tests

| Feature | Path | What it does |
| --- | --- | --- |
| testing | `content/_feature-test/` | Graph that uses every feature |
| testing | `content/_feature-test-undated/` | The same features with no dates (free mode) |
| testing | `content/_stress/` (generated, not tracked) | 200-node performance graph from `cg stress` |
| testing | `e2e/package.json`, `e2e/package-lock.json`, `e2e/playwright.config.ts`, `e2e/serve.mjs` | Playwright setup and the static server for the e2e build |
| testing | `e2e/tests/` | The e2e scenarios (`graph`, `drag`, `persistence`, `overlay`, `navigation`, `sidebar`, `index`, `filters`, `routing`, `accessibility`) and `window.__cgTest` helpers |
| accessibility | `e2e/tests/accessibility.spec.ts`, `crates/content-model/src/contrast.rs` | Keyboard walkthrough, text contrast and reduced-motion scenarios; the category-color contrast warning |
| testing | `crates/app/dist-e2e/` (generated, not tracked) | The release build with `test-hooks` that e2e runs against |
| testing | `crates/app/src/test_hooks.rs` | `window.__cgTest`, only with the `test-hooks` feature |
| publishing | `content/assignment/` | The assignment graph (the causes of the Civil War) |
| publishing | `content/README.md` | What each graph folder is |

## Tooling and docs

| Feature | Path | What it does |
| --- | --- | --- |
| publishing | `.github/workflows/pages.yml` | Test → check → bundle → build → deploy to GitHub Pages |
| publishing | `.github/workflows/release.yml` | On a `v*` tag: builds `dist.tar.gz` and the three `cg-*` binaries and attaches them to a release |
| publishing | `AUTHORING.md` | The author guide, for non-programmers |
| agent-commands | `AGENTS.md`, `CLAUDE.md`, `.claude/commands/resolve.md` | Contributor rules and the `/resolve` slash command |
| (repo-wide) | `README.md`, `CHANGELOG.md`, `.gitignore` | Project overview, changes, ignore rules |
| (repo-wide) | `docs/` | These docs: [README.md](README.md) is the index |
| renderer | `THIRD_PARTY_NOTICES.md` | License of the self-hosted font |

## Research notes

None yet. Notes go in `audits/`, with one line each here.
