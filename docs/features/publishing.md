# publishing

How a graph gets from Markdown to a public link without the author installing anything. GitHub Actions checks, bundles, builds and deploys to GitHub Pages on every push to `main`. This feature also owns the assignment graph folder.

## Files

- `.github/workflows/pages.yml`: test → stress → check → bundle → e2e → build → deploy.
- `.github/workflows/release.yml` (planned, M8): prebuilt app and `cg` releases.
- `content/assignment/`: the assignment graph, the causes of the American Civil War (45 dated nodes: 15 major, 30 minor; a paragraph thesis; the root `secession-and-fort-sumter`; six categories; the same two sources on every node). Its shape is checked by `sidebar.spec.ts`; see [testing](testing.md).
- `content/README.md`: what each graph folder is.

## How it works

**`pages.yml`** runs on a push to `main`:
1. Check out the repo. `rustup toolchain install` reads `rust-toolchain.toml` (stable + `wasm32-unknown-unknown`); `Swatinem/rust-cache` caches the build. Trunk is the prebuilt release binary, pinned by `TRUNK_VERSION`.
2. `cargo test --workspace`.
3. `cg stress --out content/_stress`. Each `cg` step is `cargo run -q -p cg -- …`, which reuses the binary built for the tests.
4. `cg check --format github content/*`. Problems appear as annotations on the files and as a plain-English table on the run page ([cli](cli.md)). Any error fails the run here; warnings don't.
5. `cg bundle content --out crates/app/graphs --include-tests` (test graphs are bundled, but hidden).
6. The e2e suite ([testing](testing.md)): `actions/setup-node` (Node 24, npm cache from `e2e/package-lock.json`), `npm ci` and `npx playwright install --with-deps chromium` in `e2e/`, then `npm run e2e`, which builds `crates/app/dist-e2e/` (release, `test-hooks`) and runs Playwright against it. On failure, `e2e/test-results/` (traces) is uploaded as an artifact for 7 days.
7. `trunk build --release --public-url /<repo-name>/` in `crates/app/` (the repo name comes from `github.event.repository.name`).
8. `actions/configure-pages`, `actions/upload-pages-artifact` with `crates/app/dist`, then `actions/deploy-pages` in a separate `deploy` job (environment `github-pages`).

If any step fails, nothing is deployed, and the last good version stays online.

**How authors work** (no Rust needed):
- On the GitHub website: edit a `.md` file, or upload files, and commit. The site updates about two minutes later.
- Or locally in Obsidian or any editor, then push with GitHub Desktop.
- Layout changes: **Download layout**, then upload ([persistence](persistence.md)).

**After the assignment (M8):** a **template repository** (GitHub's "Use this template") that holds only `content/` and a workflow. The workflow downloads a **prebuilt release** (WASM app and `cg` binary) from this repo's `release.yml`, so authors' builds take seconds and never compile Rust. Authors then get their own site at `https://<user>.github.io/<repo>/`.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--public-url` | `pages.yml` | `/<repo-name>/` | Base path of the GitHub Pages project site |
| `TRUNK_VERSION` | `pages.yml` | `0.22.2` | Trunk release used in CI; keep it close to the one developers use |
| Pages source | repo Settings → Pages | "GitHub Actions" | Must be set once, by hand, in the GitHub UI |

## Tests

- The workflow itself is the test: a push must deploy, and a broken link in content must fail at step 4 with a readable message.
- Before pushing, the content steps can be run locally from the repo root, in the same order: `cargo run -p cg -- stress --out content/_stress`, then `check --format github content/*` (set `GITHUB_STEP_SUMMARY` to a file to see the summary), then `bundle content --out crates/app/graphs --include-tests`.

## Changes

- 2026-12-09: `content/assignment/` holds the real assignment graph, "What caused the Civil War?", in place of the First World War placeholder: 15 major and 30 minor dated nodes (1803–1861), with the categories `legislative`, `judicial`, `political`, `territorial`, `social` and `violence`. The author's two sources are on every node, because `overview.md` has no `sources` field. Every edge has a `strength`, written on both ends: `strong` for a direct cause within the same theme (the Mexican-American War line, for example), `moderate` for some causality, `weak` for only a thematic link or the same people involved. `cg check content/*` reports no problems; `sidebar.spec.ts` checks the new shape. **Not yet published:** the author proofreads it in `trunk serve` before committing and pushing.
- 2026-12-08: `content/assignment/` holds the placeholder graph ("What caused the First World War?", 51 nodes) in place of the stub, and the landing page goes straight to it while it is the only visible graph ([M6](../roadmap.md)). `cg check content/*` reports no problems for it. **Not yet published:** the push that deploys it waits for the user's approval.
- 2026-12-08: The e2e step runs the Playwright suite against a release build with test hooks, and keeps traces of a failed run ([M2](../roadmap.md)).
- 2026-12-08: The stress, check and bundle steps run `cg` for real; `content/assignment/` gets a placeholder `overview.md` so that the check passes ([M1](../roadmap.md)).
- 2026-12-08: `pages.yml` runs unit tests, builds with Trunk and deploys to Pages; the steps for `cg stress`, `cg check`, `cg bundle` and e2e are placeholders until M1 and M2. The first run (push of M0) deployed in about 3 minutes, and the live page draws the box ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M0](../roadmap.md); template repo in [M8](../todo/publishing-m8-author-template.md)).

## Gotchas

- **Pushing to `main` publishes.** Agents don't push unless asked ([AGENTS.md](../../AGENTS.md#conventions)).
- GitHub Pages project sites live under `/<repo-name>/`, so the build needs `--public-url`, and every asset path must be relative.
- Routing uses the URL hash, so deep links never hit GitHub Pages' 404 page.
- The repository is `soldierdonkey/causality` (remote `origin`). Pages must use the source "GitHub Actions" (Settings → Pages), or `deploy-pages` fails.
