---
title: First event
kind: major
date: 1919-06-28
category: political
position: { y: 2 }
leads_to:
  - target: second-event
    label: Leads to the second event
    strength: strong
caused_by:
  - target: first-world-war
    label: Defeat and the peace conference
sources:
  - "A placeholder source, 2026."
  - "[A source with a link](https://example.org/source)"
---

The root node. A major node with a day-precision date, a category, a row-only
position, an outgoing edge, an incoming edge that `first-world-war` also writes
(with the same label, so no warning), and two sources.

It leads to [[second-event]], and follows [[first-world-war|the long range]].

![The test pattern again, from a node file](../images/test-pattern.png)
