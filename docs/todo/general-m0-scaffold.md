# general-m0-scaffold

Set up the workspace, an app that draws one rectangle, and deployment to GitHub Pages, so that every later milestone builds on a pipeline that already deploys.

- **Feature:** `general` (touches [app-shell](../features/app-shell.md), [renderer](../features/renderer.md), [cli](../features/cli.md), [publishing](../features/publishing.md), [testing](../features/testing.md))
- **Added:** 2026-12-08
- **Progress:** 0/10 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** pushing to `main` deploys a page that draws a rounded rectangle.

## Steps

- [ ] `git init` and commit the docs and skeleton as they are (user approval)
- [ ] Workspace `Cargo.toml` with the five crates; `rust-toolchain.toml` (stable + `wasm32-unknown-unknown`)
- [ ] `cg-content-model` and `cg-layout`: empty libraries with one passing test each
- [ ] `cg` binary: `--help` lists `check`, `bundle`, `apply-layout`, `stress` (stubs that exit with "not yet implemented")
- [ ] `crates/app`: Trunk `index.html`, Leptos client-side mount, full-window canvas
- [ ] `crates/renderer`: wgpu on WebGL2 clears the canvas and draws one SDF rounded rectangle
- [ ] `content/_feature-test/` stub: `overview.md` + two nodes (format from [data-map](../data-map.md))
- [ ] `.github/workflows/pages.yml`: test → build → deploy, with `--public-url`; steps for `check`, `bundle` and e2e are placeholders for now
- [ ] Create the GitHub repo, add the remote, set Pages source to "GitHub Actions", push (**user does or approves**: this publishes)
- [ ] Update the feature docs (Files, Changes), the feature map (drop "(planned)"), and the README getting-started section

## Files

- `Cargo.toml`, `rust-toolchain.toml`
- `crates/content-model/`, `crates/layout/`, `crates/renderer/`, `crates/cli/`, `crates/app/`
- `content/_feature-test/`
- `.github/workflows/pages.yml`
- `docs/feature-map.md`, `docs/features/*.md`, `README.md`

## Notes

- 2026-12-08: Creating the GitHub repo and pushing to it are outward-facing (pushing publishes the site), so ask before each.
