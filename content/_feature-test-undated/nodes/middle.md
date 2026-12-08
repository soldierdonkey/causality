---
title: Middle
category: economic
position: [6, 1]
caused_by:
  - target: start-here
    label: A conflicting label
leads_to:
  - target: end-node
    strength: weak
---

Its `caused_by` repeats the edge from [[start-here]] with a different label, so
`cg check` warns. Its position uses the `[x, y]` form.
