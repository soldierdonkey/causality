# publishing

How a graph gets from Markdown to a public link without the author installing anything. GitHub Actions checks, bundles, builds and deploys to GitHub Pages on every push to `main`. This feature also owns the assignment graph folder.

## Files

- `.github/workflows/pages.yml`: test → stress → check → bundle → e2e → build → deploy.
- `.github/workflows/release.yml`: on a `v*` tag, builds the prebuilt app and `cg` and attaches them to a release.
- `AUTHORING.md`: the author guide, for non-programmers: starting from the template, the file format, editing on GitHub, reading `cg check` errors, Download layout, `watermark: false` and upgrading. Keep it in step with [data-map](../data-map.md).
- the template repository `soldierdonkey/causality-template` (a separate repo; not in this one): `content/example/`, `.causality-version`, `README.md`, `.github/workflows/pages.yml`.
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

**`release.yml`** runs when a `v*` tag is pushed (the first is `v0.1.0`; below 1.0, a breaking format change bumps the minor). Three kinds of job, then a fourth that publishes:
1. `app`: `cargo test --workspace`, then `trunk build --release --public-url ./` with an empty `graphs/index.json` in place (`index.html` copies `graphs/`, and the build fails without it), then removes `dist/graphs`. The relative base means the same `dist/` works under any `/<repo>/`. The result is packed as `dist.tar.gz`.
2. `cg`: a matrix that builds `cargo build --release -p cg` on Linux, macOS (Apple silicon) and Windows, and renames the binary `cg-linux-x86_64`, `cg-macos-aarch64` or `cg-windows-x86_64.exe`.
3. `publish`: collects the four files and runs `gh release create <tag> … --generate-notes`.

**The template repository** (GitHub's "Use this template"; `soldierdonkey/causality-template`) holds only `content/example/` (an overview and six nodes about the printing press), `.causality-version` and a workflow, so authors never compile Rust. Its `pages.yml` runs on each push to `main` (and by hand):
1. Read the version from `.causality-version` (for example `v0.1.0`) and `gh release download` that release's `dist.tar.gz` and `cg-linux-x86_64` from this repo. A missing version is an error annotation on `.causality-version`.
2. Unpack `dist.tar.gz` into `dist/`, run `cg check --format github content/*` (an error stops the deploy), then `cg bundle content --out dist/graphs`.
3. Upload `dist/` and deploy to Pages, as `pages.yml` here does.

The template pins one release, so an author's site never changes until they edit `.causality-version`. A format change (AGENTS.md rule 9) then shows as a linter message, only when the author chooses to upgrade. Authors get their own site at `https://<user>.github.io/<repo>/`. The guide is `AUTHORING.md`; the template's `README.md` only points to it, so there is one copy.

## Config / tunables

| Key | File | Default | Effect |
| --- | --- | --- | --- |
| `--public-url` | `pages.yml` | `/<repo-name>/` | Base path of the GitHub Pages project site |
| `TRUNK_VERSION` | `pages.yml` | `0.22.2` | Trunk release used in CI; keep it close to the one developers use |
| Pages source | repo Settings → Pages | "GitHub Actions" | Must be set once, by hand, in the GitHub UI (also in an author's repository; `AUTHORING.md` says so) |
| `.causality-version` | template repo | `v0.1.0` | The release the template's workflow downloads. Authors edit it to upgrade. |
| `--public-url` | `release.yml` | `./` | Relative, so one `dist.tar.gz` works under any `/<repo>/` |
| `TRUNK_VERSION` | `release.yml` | `0.22.2` | Keep it equal to the one in `pages.yml` |

## Tests

- `release.yml` and the template's `pages.yml` are tested by running them (a tag, and a push to a template copy). Before tagging, check the same steps locally: build as `release.yml` does, unpack into a scratch folder, `cg bundle <content> --out <scratch>/dist/graphs`, serve `<scratch>` so that `dist/` sits under a subpath, and look at it in a browser. The `/some/deep/repo/` check is how the relative base was verified.
- The workflow itself is the test: a push must deploy, and a broken link in content must fail at step 4 with a readable message.
- Before pushing, the content steps can be run locally from the repo root, in the same order: `cargo run -p cg -- stress --out content/_stress`, then `check --format github content/*` (set `GITHUB_STEP_SUMMARY` to a file to see the summary), then `bundle content --out crates/app/graphs --include-tests`.

## Changes

- 2026-12-11: M8 pieces: `AUTHORING.md` (the author guide, including how to turn the watermark off), `release.yml`, and the template repository's files, prepared locally. Checked: `cargo test --workspace`; `cg check content/*`; by hand, the `release.yml` build steps run locally (`trunk build --release --public-url ./` with the empty `graphs/index.json`), the template's steps run locally (unpack, `cg check`, `cg bundle content --out dist/graphs`), and the result served under `/some/deep/repo/` and opened in Chromium: the graph and watermark drew, the font loaded, and every request (page, JS, WASM, CSS, `graphs/*.json`, fonts) returned 200. Then `v0.1.0` was tagged: the Release run passed and attached `dist.tar.gz` and the three `cg-*` binaries. The template repository `soldierdonkey/causality-template` was created (public, a template); its first run downloaded the release and passed `cg check` and `cg bundle`, and stopped at `configure-pages` because Pages isn't enabled there, as for any new copy until its author sets the source. A throwaway copy of the template then went through the guide to a live site and the edit flows (a typo failing the check with a readable annotation, a fix deploying, a bad `.causality-version`, `watermark: false`); see the todo's Notes. **Not yet done:** a non-programmer trying the guide.
- 2026-12-09: `content/assignment/` holds the real assignment graph, "What caused the Civil War?", in place of the First World War placeholder: 15 major and 30 minor dated nodes (1803–1861), with the categories `legislative`, `judicial`, `political`, `territorial`, `social` and `violence`. The author's two sources are on every node, because `overview.md` has no `sources` field. Every edge has a `strength`, written on both ends: `strong` for a direct cause within the same theme (the Mexican-American War line, for example), `moderate` for some causality, `weak` for only a thematic link or the same people involved. `cg check content/*` reports no problems; `sidebar.spec.ts` checks the new shape. **Not yet published:** the author proofreads it in `trunk serve` before committing and pushing.
- 2026-12-08: `content/assignment/` holds the placeholder graph ("What caused the First World War?", 51 nodes) in place of the stub, and the landing page goes straight to it while it is the only visible graph ([M6](../roadmap.md)). `cg check content/*` reports no problems for it. **Not yet published:** the push that deploys it waits for the user's approval.
- 2026-12-08: The e2e step runs the Playwright suite against a release build with test hooks, and keeps traces of a failed run ([M2](../roadmap.md)).
- 2026-12-08: The stress, check and bundle steps run `cg` for real; `content/assignment/` gets a placeholder `overview.md` so that the check passes ([M1](../roadmap.md)).
- 2026-12-08: `pages.yml` runs unit tests, builds with Trunk and deploys to Pages; the steps for `cg stress`, `cg check`, `cg bundle` and e2e are placeholders until M1 and M2. The first run (push of M0) deployed in about 3 minutes, and the live page draws the box ([M0](../roadmap.md)).
- 2026-12-08: Planned. Not yet built ([M0](../roadmap.md); template repo in [M8](../todo/publishing-m8-author-template.md)).

## Gotchas

- `release.yml` is triggered by pushing a tag, so tagging publishes a release that every template copy can then pin. Agents don't tag or push unless asked.
- The template workflow reads releases of this repo, so the repo must stay public.
- `AUTHORING.md` names buttons and messages by their exact text (**Download layout**, **Add file** → **Upload files**, the checker's phrases). Change it when they change.
- **Pushing to `main` publishes.** Agents don't push unless asked ([AGENTS.md](../../AGENTS.md#conventions)).
- GitHub Pages project sites live under `/<repo-name>/`, so the build needs `--public-url`, and every asset path must be relative.
- Routing uses the URL hash, so deep links never hit GitHub Pages' 404 page.
- The repository is `soldierdonkey/causality` (remote `origin`). Pages must use the source "GitHub Actions" (Settings → Pages), or `deploy-pages` fails.
