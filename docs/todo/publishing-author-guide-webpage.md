# publishing-author-guide-webpage

Make a webpage for the author guide, to replace or sit alongside `AUTHORING.md`, and a project landing page in front of it, so a visitor who arrives at the web address knows what Causality is and where to go next (read the guide, start from the template, see an example graph). A page can show what the guide only describes (screenshots of GitHub's buttons, a live example, the checker's messages) and is easier for a non-programmer to open than a Markdown file on GitHub.

- **Feature:** `publishing` ([doc](../features/publishing.md))
- **Added:** 2026-12-11
- **Progress:** 0/8 (keep in sync with the row in [../TODO.md](../TODO.md))
- **Done when:** a non-programmer can follow the guide from a web address (not from GitHub's file view) to a live graph, and there is still only one copy of the guide's text.

## Open questions

Run `/resolve` on this todo before starting.

- **Replace or add?** Does `AUTHORING.md` go away (the template's `README.md` then points to the page), or stay as the source the page is built from? The M8 decision "`AUTHORING.md` lives only in this repo" in [publishing-m8-author-template.md](publishing-m8-author-template.md) says one copy; the page must not become a second one.
- **Where does it live?** Options: a route of the existing app site (GitHub Pages, deployed on a push to `main`), a separate Pages site for the docs, or a page built into the template's own site.
- **How is it built?** AGENTS.md says app logic is in Rust and JavaScript appears only in `e2e/`. So a generator is probably a `cg` command (for example `cg guide`) or a Rust build step that turns `AUTHORING.md` into HTML. Check this against [decisions.md](../decisions.md) first.
- **What does the page add over the Markdown?** Candidates: screenshots of the GitHub steps (they go stale when GitHub changes), a sticky table of contents, copy buttons on code blocks, the example graph embedded, and a short error-message lookup that matches the checker's exact text.
- **What is the landing page, and where does it sit?** Not the app's `#/` page: that one lists a deployed site's graphs ([app-shell](../features/app-shell.md), `landing.rs`), so call this one the *project landing page* in docs to avoid the clash. Decide: is it the root of the same site as the guide (the guide is a second page, linked from it)? Does it live in the template's site too, or only on the project's? What does it hold? Candidates: one sentence on what Causality is, the example graph embedded or linked, three buttons ("Read the guide", "Use the template", "See the code"), and a screenshot or short loop of a graph. Keep its text short and in one place, and don't duplicate the guide's.
- **Does the result of the non-programmer test** (the open M8 step) change what the page should be? If that test is still pending, it may be worth running it first.

## Steps

- [ ] Settle the open questions above (`/resolve`) and record the decisions in a Decisions table here and in `docs/decisions.md`
- [ ] Choose the source of truth and the generator, and write a first page from the current guide
- [ ] Write the project landing page (what Causality is, links to the guide, the template and an example graph) and link the two pages to each other
- [ ] Add what the page offers over the Markdown (the chosen candidates), and keep text in one place
- [ ] Deploy it, and point `README.md`, the template's `README.md` and `AUTHORING.md` at it (or the other way round)
- [ ] Check the landing page and the guide page by hand on a narrow and a wide screen, and that every link and anchor works
- [ ] Add e2e coverage if the pages are served by the app site, or say that none applies ([testing](../features/testing.md))
- [ ] Update `docs/features/publishing.md`, the feature map, `docs/README.md` and CHANGELOG.md

## Files

Paths this todo is expected to touch (repo-relative, in backticks). Refine after `/resolve`.

- `AUTHORING.md`
- `README.md`
- the landing page's source (path settled in `/resolve`)
- `docs/features/publishing.md`, `docs/feature-map.md`, `docs/README.md`, `docs/decisions.md`
- `.github/workflows/` (if the page is built or deployed there)
- `crates/cli/` (if the generator is a `cg` command)
- the template repository `soldierdonkey/causality-template` (separate repo: **user creates or approves**): `README.md`

## Notes

- 2026-12-11: Added on request. Not yet resolved; see the open questions.
- 2026-12-11: Landing page added to the plan on request (open question, a step, e2e/hand-check steps). Progress went from 0/6 to 0/8.
