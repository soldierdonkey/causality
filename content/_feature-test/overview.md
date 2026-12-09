---
title: Feature test
thesis: >
  A test graph that uses *every* feature of the format: every date form,
  ranges, BCE, undated and unplaced nodes, categories and raw colors, edges
  written from either end, cycles, every strength, images, wiki links and
  sources. Its events are labels for what they test, not history.
root: first-event
categories:
  political: "#b03a2e"
  economic: "#2e86c1"
  military: "#566573"
  social: "#b9770e"
---

This graph is for contributors and the end-to-end tests. It is hidden from the
landing page unless `?debug` is set. Its checklist is in
`docs/features/testing.md`.

Start at the root, [[first-event]], or jump to [[first-world-war|the long
range]] or the BCE nodes, such as [[caesar-assassinated]].

![A test pattern in four category colors](images/test-pattern.png)

`cg check` reports three warnings here on purpose: a conflicting edge label
(`second-event`), an ignored `x` (`x-ignored`), and an undated node in a dated
graph (`undated-node`).
