## Content check

**5 errors, 1 warning.** Errors stop the site from updating until they are fixed. Warnings don't.

### `tests/fixtures/check/broken`

| | Where | Problem |
| --- | --- | --- |
| ❌ Error | `nodes/treaty-of-versailles.md`, line 3 | `date: June 1919` isn't a date this app understands. Try `1919-06`. |
| ❌ Error | `nodes/treaty-of-versailles.md`, line 4 | `category: politcal` isn't defined in overview.md. The categories are: `political`. Did you mean `political`? |
| ❌ Error | `nodes/treaty-of-versailles.md`, line 6 | `leads_to` points to `weimar-hyperinflaton`, which doesn't exist. Did you mean `weimar-hyperinflation`? |
| ❌ Error | `nodes/treaty-of-versailles.md`, line 10 | The image `../images/signing.jpeg` doesn't exist. Did you mean `../images/signing.jpg`? |
| ⚠️ Warning | `nodes/weimar-hyperinflation.md`, line 4 | `tags` isn't a field this app knows, so it is ignored. |
| ❌ Error | `overview.md`, line 3 | `root: treaty-of-versailes` names a node that doesn't exist. Did you mean `treaty-of-versailles`? |

### `tests/fixtures/check/clean`

✅ No problems.

