# publishing-m8-author-template

Let other non-programmers make their own graphs: an author guide, a template repository, and prebuilt releases, so authors never compile Rust.

- **Feature:** `publishing` ([doc](../features/publishing.md))
- **Added:** 2026-12-08
- **Progress:** 7/8 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** a non-programmer publishes a new graph from the template using only `AUTHORING.md`.

## Decisions

Settled on 2026-12-11. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Release selection | The template pins a release in `.causality-version` (for example `v1.2.0`); its workflow downloads exactly that release from `soldierdonkey/causality`. No auto-upgrade PR for now. |
| Base path | The release builds once with `trunk build --release --public-url ./`, so the same `dist/` works under any `/<repo>/`. Verify it under a subpath (WASM loader and assets) before tagging. |
| `cg` platforms | `cg-linux-x86_64`, `cg-macos-aarch64`, `cg-windows-x86_64.exe` (a build matrix). The template workflow uses the Linux one. |
| Release trigger | Manual `v*` tag, starting at `v0.1.0`; while below 1.0, a breaking format change bumps the minor. Assets: `dist.tar.gz` and the three `cg-*` binaries. |
| Template repo | `soldierdonkey/causality-template` (a GitHub template repository) with `content/example/`: an overview and about 5 nodes showing dates, edges and categories. |
| Guide home | `AUTHORING.md` lives only in this repo. The template's `README.md` is a short pointer to its URL on GitHub. |

## Steps

- [x] `AUTHORING.md`: the content format in plain language, editing on GitHub, reading `cg check` errors, Download layout, turning the watermark off, and how to upgrade (edit `.causality-version`)
- [x] `release.yml`: on a `v*` tag, build `dist/` with `--public-url ./` and `cg` for Linux, macOS and Windows, and attach `dist.tar.gz` and the binaries. Written; the build steps and the subpath were checked locally (see Notes)
- [x] Push the `v0.1.0` tag and check that the release has `dist.tar.gz` and the three `cg-*` binaries
- [x] Template repo files, prepared in a local folder (`../causality-template`, not on GitHub): `content/example/` + `.causality-version` + a short `README.md` linking to `AUTHORING.md` + a workflow that downloads that release, checks, bundles and deploys
- [x] Create `soldierdonkey/causality-template` on GitHub as a template repository and push those files
- [x] Make a copy with "Use this template", follow `AUTHORING.md` through to a live site, and fix whatever the guide got wrong
- [ ] Test with a non-programmer, and fix what confuses them
- [x] Update docs, the README, and CHANGELOG (revisit once the release and the template are live)

## Files

- `AUTHORING.md`
- `.github/workflows/release.yml`
- the template repository `soldierdonkey/causality-template` (separate repo: **user creates or approves**): `content/example/`, `.causality-version`, `README.md`, `.github/workflows/pages.yml`
- `docs/features/publishing.md`, `docs/feature-map.md`, `docs/README.md`, `docs/data-map.md`, `README.md`, `CHANGELOG.md`

## Notes

- 2026-12-11: Release selection. Considered pinned file, always-latest, and pinned plus a scheduled upgrade PR. Chose the pinned file: authors' sites never change underneath them, and a format-change linter message (AGENTS.md rule 9) appears only when the author chooses to upgrade. The upgrade PR can be added later without changing the template's layout.
- 2026-12-11: Done locally, nothing pushed. `release.yml` written. Its build steps were run by hand (`trunk build --release --public-url ./` with `graphs/index.json` = `{"graphs":[]}`, then `rm -rf dist/graphs`); the template's steps were run by hand against that build (`cg check`, `cg bundle content --out dist/graphs`); the result was served under `/some/deep/repo/` and opened in Chromium (Playwright): the graph drew, the font loaded, every request returned 200. The `dist.tar.gz` was 1.4 MB. The template's files are in `/Users/noalev/Code/causality-template` (a local git repo with no remote). Not run for real: the `release.yml` matrix and the `gh release download` step, which need the tag and a copy of the template on GitHub.
- 2026-12-11: `.causality-version` holds `v0.1.0`, which doesn't exist until the tag is pushed, so the template's first run would fail with the "Version … doesn't exist" annotation. Create the template repository only after the release exists.
- 2026-12-11: `v0.1.0` tagged and pushed (commit `1cb9e41`, which is not yet on `origin/main`). The Release run passed and the release has `dist.tar.gz` (1.4 MB), `cg-linux-x86_64`, `cg-macos-aarch64` and `cg-windows-x86_64.exe`. `soldierdonkey/causality-template` is created (public, marked as a template). Its first run did download, check and bundle correctly, then failed at `configure-pages` because Pages isn't enabled on that repo: the step `AUTHORING.md` tells authors to do first. Not yet tried: a copy of the template with Pages enabled, through to a deployed site.
- 2026-12-11: End-to-end test of a throwaway copy (`soldierdonkey/causality-template-test`, made with `gh repo create --template`; Pages enabled through the API, the same setting as the guide's step 3). A run started on its own after creation and passed; the manual **Run workflow** also passed, and the live site loaded under `/causality-template-test/` with every request 200. Then, by git push (the same as a GitHub web edit): a mistyped `leads_to` target failed the check with an annotation on the right file and line ("Did you mean `gutenberg-bible`?") and the site stayed as it was; the fix, a new event and `watermark: false` deployed, and the live bundle had the new event and no watermark; a nonexistent `.causality-version` failed with the "Version v9.9.9 doesn't exist" annotation. The guide's step 4 was reworded (a run may already have started). Not tried: the GitHub web editor itself, and the check's Summary table on the run page.
