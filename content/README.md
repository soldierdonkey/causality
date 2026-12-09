# content

Graphs, one folder per graph (`content/<graph-id>/`). The folder name is the graph's id, and the id appears in its URL (`#/<graph-id>`).

| Folder | What it is |
| --- | --- |
| `assignment/` | The assignment graph. A placeholder on the causes of the First World War until the topic is known. |
| `_feature-test/` | Uses every feature; reachable only with `?debug` |
| `_feature-test-undated/` | No dates, so it tests free mode |
| `_stress/` | 200 generated nodes. Not tracked; made by `cg stress`. |

The file format (node files, `overview.md`, dates, positions) is in [../docs/data-map.md](../docs/data-map.md). Test graphs are described in [../docs/features/testing.md](../docs/features/testing.md).
