# publishing-m8-author-template

Let other non-programmers make their own graphs: an author guide, a template repository, and prebuilt releases, so authors never compile Rust.

- **Feature:** `publishing` ([doc](../features/publishing.md))
- **Added:** 2026-12-08
- **Progress:** 0/5 (keep in sync with the row in [../TODO.md](../TODO.md))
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

- [ ] `AUTHORING.md`: the content format in plain language, editing on GitHub, reading `cg check` errors, Download layout, and how to upgrade (edit `.causality-version`)
- [ ] `release.yml`: on a `v*` tag, build `dist/` with `--public-url ./` (check it under a subpath) and `cg` for Linux, macOS and Windows, and attach `dist.tar.gz` and the binaries
- [ ] Template repo `causality-template`: `content/example/` + `.causality-version` + a short `README.md` linking to `AUTHORING.md` + a workflow that downloads that release, checks, bundles and deploys
- [ ] Test with a non-programmer, and fix what confuses them
- [ ] Update docs, the README, and CHANGELOG

## Files

- `AUTHORING.md`
- `.github/workflows/release.yml`
- the template repository `soldierdonkey/causality-template` (separate repo: **user creates or approves**): `content/example/`, `.causality-version`, `README.md`, `.github/workflows/pages.yml`

## Notes

- 2026-12-11: Release selection. Considered pinned file, always-latest, and pinned plus a scheduled upgrade PR. Chose the pinned file: authors' sites never change underneath them, and a format-change linter message (AGENTS.md rule 9) appears only when the author chooses to upgrade. The upgrade PR can be added later without changing the template's layout.
