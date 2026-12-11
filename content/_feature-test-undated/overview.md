---
title: Feature test (undated)
thesis: >
  The feature test without dates. With no dated node, the timeline turns off
  and the graph is in free mode, where every node can move in both
  directions. The relation is renamed, as a graph of battles would.
root: start-here
watermark: false
categories:
  political: "#b03a2e"
  economic: "#2e86c1"
  military: "#566573"
  social: "#b9770e"
relation:
  outgoing: Followed by
  incoming: Preceded by
---

This graph is for contributors and the end-to-end tests. It is hidden from the
landing page unless `?debug` is set.

Start at [[start-here]], or open [[end-node|the last node]].

![A test pattern in four category colors](images/test-pattern.png)

`cg check` reports one warning here on purpose: a conflicting edge label
(`middle`).
