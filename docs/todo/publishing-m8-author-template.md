# publishing-m8-author-template

Let other non-programmers make their own graphs: an author guide, a template repository, and prebuilt releases, so authors never compile Rust.

- **Feature:** `publishing` ([doc](../features/publishing.md))
- **Added:** 2026-12-08
- **Progress:** 0/5 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** a non-programmer publishes a new graph from the template using only `AUTHORING.md`.

## Steps

- [ ] `AUTHORING.md`: the content format in plain language, editing on GitHub, reading `cg check` errors, Download layout
- [ ] `release.yml`: on a tag, build and attach the WASM app (`dist/`) and `cg` binaries
- [ ] Template repo: `content/` + a workflow that downloads the release, checks, bundles and deploys
- [ ] Test with a non-programmer, and fix what confuses them
- [ ] Update docs, the README, and CHANGELOG

## Files

- `AUTHORING.md`
- `.github/workflows/release.yml`
- the template repository (separate repo: **user creates or approves**)

## Notes
