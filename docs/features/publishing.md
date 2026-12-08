# publishing

How a graph gets from Markdown to a public link without the author installing anything. GitHub Actions checks, bundles, builds and deploys to GitHub Pages on every push to `main`. This feature also owns the assignment graph folder.

## Files

- `.github/workflows/pages.yml` (planned): test → check → bundle → build → deploy.
- `.github/workflows/release.yml` (planned, M8): prebuilt app and `cg` releases.
- `content/assignment/`: the assignment graph (placeholder until the topic is known; see [testing](testing.md)).
- `content/README.md`: what each graph folder is.

## How it works

**`pages.yml`** runs on a push to `main`:
1. Check out the repo. Install stable Rust with `wasm32-unknown-unknown` and Trunk (both cached).
2. `cargo test --workspace`.
3. `cg stress --out content/_stress`.
4. `cg check --format github content/*`. Problems appear as annotations on the files and as a plain-English table on the run page ([cli](cli.md)).
5. `cg bundle content --out crates/app/graphs --include-tests` (test graphs are bundled, but hidden).
6. Run the e2e suite against `trunk serve` ([testing](testing.md)).
7. `trunk build --release --public-url /<repo-name>/` in `crates/app/`.
8. `actions/upload-pages-artifact` with `crates/app/dist`, then `actions/deploy-pages`.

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
| Pages source | repo Settings → Pages | "GitHub Actions" | Must be set once, by hand, in the GitHub UI |

## Tests

- The workflow itself is the test: a push must deploy, and a broken link in content must fail at step 4 with a readable message.

## Changes

- 2026-12-08: Planned. Not yet built ([M0](../todo/general-m0-scaffold.md); template repo in [M8](../todo/publishing-m8-author-template.md)).

## Gotchas

- **Pushing to `main` publishes.** Agents don't push unless asked ([AGENTS.md](../../AGENTS.md#conventions)).
- GitHub Pages project sites live under `/<repo-name>/`, so the build needs `--public-url`, and every asset path must be relative.
- Routing uses the URL hash, so deep links never hit GitHub Pages' 404 page.
- A GitHub repository and remote don't exist yet. Creating them is a step in [M0](../todo/general-m0-scaffold.md), for the user to do or approve.
