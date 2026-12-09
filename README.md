# Causal History Graph

A Rust + WebAssembly web app that turns a folder of Markdown files into an interactive **timeline graph of historical events and how they connect**.

- Each event is a Markdown file, and each connection is a directed arrow.
- Time runs left to right.
- Readers open any event to read about it, then follow the arrows from cause to effect.

It is for students making graded history projects, the professors who grade them, and teachers who assign a graph as homework. Who it's for and why: [docs/vision.md](docs/vision.md). Changes: [CHANGELOG.md](CHANGELOG.md).

**Status: M6 (sidebar, filters, routing), built and deployed; the feel of the transitions and fly-to not yet confirmed by hand.** Every push to `main` runs the unit and end-to-end tests and deploys the app to <https://soldierdonkey.github.io/causality/>. The app draws a bundled graph with WebGL2: nodes with titles, date-range whiskers, curved arrows, hover highlighting, tooltips and a time ruler, with pan and zoom. Events sit on a timeline without overlapping and can be dragged; the arrangement is saved in the reader's browser, and authors can download it back into their files. Clicking an event opens its Markdown in an overlay that the camera dives into; arrow buttons in the overlay's margins, its lists and its links take you from event to event without closing it, and clicking an arrow on the map frames its two events. A sidebar beside the map has the thesis, essay, legend, filters and a keyboard-friendly index of every event, and every event has its own address, so links and the Back button work. The assignment graph is a placeholder on the causes of the First World War until the real topic is known. Work is tracked in [docs/roadmap.md](docs/roadmap.md).

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/content-model/` | Reads and validates a graph's Markdown files. Also rewrites positions into them. See [content-model](docs/features/content-model.md). |
| `crates/layout/` | Timeline mapping, grid, auto-placement, physics, and dragging. See [layout](docs/features/layout.md). |
| `crates/renderer/` | WebGL drawing (wgpu), camera, and picking. See [renderer](docs/features/renderer.md). |
| `crates/cli/` | The `cg` command: `check`, `bundle`, `apply-layout`, `stress`. See [cli](docs/features/cli.md). |
| `crates/app/` | The Leptos web app that ties it together: overlay, sidebar, filters, routing. See [app-shell](docs/features/app-shell.md). |
| `content/` | Graphs, one folder each. Test graphs start with `_`. Format: [docs/data-map.md](docs/data-map.md). |
| `e2e/` | Playwright end-to-end tests that run against the test graphs. See [testing](docs/features/testing.md). |
| `.github/workflows/` | Checks, builds, and deploys to GitHub Pages. See [publishing](docs/features/publishing.md). |
| `.claude/commands/` | Claude Code slash commands (`/resolve`). See [agent-commands](docs/features/agent-commands.md). |
| `docs/` | Contributor docs. See [docs/README.md](docs/README.md). |
| `CHANGELOG.md` | Changes readers or authors would notice, newest first. |

For a map of every file and the feature it belongs to, see **[docs/feature-map.md](docs/feature-map.md)**.

These are not tracked (see [.gitignore](.gitignore)): build output (`target/`, `dist/`), generated graphs (`content/_stress/`, `crates/app/graphs/`), and e2e dependencies.

## Getting started

### Authors (writing a graph)

The author guide (`AUTHORING.md`) arrives in [M8](docs/todo/publishing-m8-author-template.md). Until then:
- The file format is in [docs/data-map.md](docs/data-map.md).
- Edit the `.md` files on GitHub (or in any editor) and push. GitHub Actions checks them and publishes the site ([publishing](docs/features/publishing.md)).

### Developers

Install [rustup](https://rustup.rs) and Trunk once. `rust-toolchain.toml` pins stable Rust and adds the `wasm32-unknown-unknown` target automatically.

```sh
cargo install trunk        # or: brew install trunk

cargo test --workspace     # all unit tests
cargo run -p cg -- --help  # the cg command
```

The content commands, in the order CI runs them ([cli](docs/features/cli.md)); `apply-layout` is for authors who work with a local copy:

```sh
cargo run -p cg -- stress --out content/_stress         # generate the 200-node stress graph
cargo run -p cg -- check content/*                      # lint every graph (--format github in CI)
cargo run -p cg -- bundle content --out crates/app/graphs --include-tests
cargo run -p cg -- apply-layout layout.json content/<graph-id>   # write a downloaded layout into the files
```

The app needs the bundle above. Then run it, or the end-to-end tests (Node.js needed once, for Playwright; see [testing](docs/features/testing.md)):

```sh
cd crates/app && trunk serve   # dev server on http://localhost:8080; open #/_feature-test, add ?debug for fps
cd e2e && npm ci && npx playwright install chromium   # once
cd e2e && npm run e2e          # release build with test hooks, then Playwright
```

## Workflow

- Commit directly to `main`. Branches and pull requests are optional.
- **Pushing to `main` publishes the site** (from M0 on), so push only work that passes its checks.
- Contributors, both people and agents: read [AGENTS.md](AGENTS.md) for the documentation, testing, and commit rules.
