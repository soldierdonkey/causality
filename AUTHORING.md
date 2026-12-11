# Making a graph with Causality

This guide shows you how to publish your own interactive graph of events and how they connect, without installing anything. You will need a free [GitHub](https://github.com) account.

Each event is a small text file, and each arrow is a line in that file. When you save a change, GitHub checks your files and updates your website a couple of minutes later.

- [Start from the template](#start-from-the-template)
- [How your files are organized](#how-your-files-are-organized)
- [The overview file](#the-overview-file)
- [An event file](#an-event-file)
- [Dates](#dates)
- [Arrows](#arrows)
- [Writing the text, links and images](#writing-the-text-links-and-images)
- [Editing on GitHub](#editing-on-github)
- [When something goes wrong](#when-something-goes-wrong)
- [Arranging the events](#arranging-the-events)
- [Turning off the credit line](#turning-off-the-credit-line)
- [Upgrading](#upgrading)

## Start from the template

1. Open <https://github.com/soldierdonkey/causality-template> and click **Use this template** → **Create a new repository**.
2. Choose a name (it becomes part of your website's address), choose **Public**, and click **Create repository**.
3. In your new repository, open **Settings** → **Pages**. Under **Build and deployment**, set **Source** to **GitHub Actions**. You only do this once.
4. Open the **Actions** tab. A run called **Initial commit** may already be going, and it may have a red cross if it started before step 3 was finished. In that case, or if there is no run, click **Publish** in the list on the left, then **Run workflow** → **Run workflow**. Wait until the newest run has a green tick (about one minute).
5. Your site is at `https://<your-username>.github.io/<repository-name>/`. The address is also on the run's page, under the **deploy** step.

You will see an example graph about the printing press. Change it into your own as described below.

## How your files are organized

```
content/
  my-graph/             the folder name is part of the graph's web address
    overview.md         the title, the argument and the colors (required)
    nodes/              one file for each event
      treaty-of-versailles.md
      weimar-hyperinflation.md
    images/             pictures, if you use any
```

- A graph's folder name appears in its address (`…/#/example`). You can keep the name `example`. To use another, create your files under a new folder: **Add file** → **Create new file**, and type a path such as `content/my-graph/overview.md`. Use lowercase letters, numbers and hyphens, and delete the old `example` folder when you're done, or the home page lists both.
- You can have more than one graph: add another folder under `content/`. The home page then lists them. With only one, the site opens it directly.
- Each event's file name (without `.md`) is its **id**, for example `treaty-of-versailles`. You use ids to draw arrows and links between events. Use lowercase letters, numbers and hyphens, and don't rename a file after you have used its id elsewhere.

## The overview file

`overview.md` has a header between two `---` lines, and an essay below it.

```markdown
---
title: What caused World War II?
thesis: >
  World War II grew less from Hitler's ambitions alone than from a chain of
  failures that made those ambitions achievable. ...
root: invasion-of-poland
categories:
  political: "#b03a2e"
  economic:  "#2e86c1"
---

Write the essay here: context, how to read the graph, a reading list.
```

| Line | What it does |
| --- | --- |
| `title` | **Required.** The heading and the browser tab. |
| `thesis` | Your argument, in a paragraph. It is shown at the top of the side panel. Start it with `>` and indent the lines under it, as above. You can use `*italics*`, `**bold**`, links and `[[event-id]]` links. |
| `root` | The id of the event the graph opens on. Without it, the whole graph is shown. |
| `categories` | The colors of your kinds of events: a name, then a color in quotes. Each event picks one with `category:`. The names become the legend and the filters. |
| `relation` | Optional wording for the lists in an event. `relation:` then two indented lines, `outgoing: Followed by` and `incoming: Preceded by`. The defaults are "Led to" and "Caused by". |
| `watermark` | Optional. See [Turning off the credit line](#turning-off-the-credit-line). |

Everything below the second `---` is the essay, shown in the side panel.

Colors are written as `"#rrggbb"`, always **in quotes**: a `#` outside quotes starts a comment, and your color would be lost. Pick colors that stand out from the pale page. The checker warns you if one is too faint.

## An event file

Each file in `nodes/` is one event. It has a header between two `---` lines, then the text.

```markdown
---
title: Treaty of Versailles
kind: major
date: 1919-06-28
category: political
leads_to:
  - target: weimar-hyperinflation
    label: Reparations burden
    strength: strong
sources:
  - "MacMillan, Margaret. *Paris 1919*. Random House, 2002."
---

The Treaty of Versailles formally ended World War I...
```

| Line | What it does |
| --- | --- |
| `title` | **Required.** Shown in the event's box and when it is opened. |
| `kind` | `major` (a solid box) or `minor` (a pale box with a colored edge). The default is `major`. Minor events can have no text. |
| `date` | When it happened. See [Dates](#dates). If no event has a date, the graph has no timeline. |
| `category` | One of the names in `overview.md`. It sets the color. |
| `color` | A single color for this event, in quotes, instead of a category. |
| `leads_to`, `caused_by` | The arrows. See [Arrows](#arrows). |
| `sources` | A list of references shown at the bottom. Put each in quotes, one `-` line per source. |

You can leave out any line except `title`. Lines that don't apply to an event can simply be missing.

Don't indent the header's top-level lines. If a value contains a colon (for example `title: Peace: the war ends`), put it in quotes: `title: "Peace: the war ends"`.

## Dates

Write the date as year-month-day. Less detail is fine.

| You write | It means |
| --- | --- |
| `1919-06-28` | a day |
| `1929-10` | a month |
| `1933` | a year |
| `1914..1918` | a range. The event is drawn with a faint bar from start to end. |
| `c. 1890` | about 1890 |
| `44 BCE` or `-44` | 44 BCE |

Write `1919-06`, not `June 1919`. If you get one wrong, the checker tells you what to write instead.

## Arrows

An arrow goes from a cause to its effect. Write it in either event's file.

```markdown
leads_to:               # in the cause's file
  - target: weimar-hyperinflation
    label: Reparations burden
    strength: strong
```

```markdown
caused_by:              # or in the effect's file
  - target: treaty-of-versailles
```

- `target` is the id of the **other** event: the file name without `.md`.
- `label` is optional: a few words that appear when someone hovers over the arrow and in the event's lists.
- `strength` is optional: `weak` (thin and dashed), `moderate` (the default) or `strong` (thick). Readers can hide the weaker arrows.
- If you write the same arrow in both files, it is still one arrow. If the labels differ, the one in `leads_to` is used, and the checker tells you.

## Writing the text, links and images

Under the header, write normally. Blank lines separate paragraphs, `**bold**` and `*italics*` work, and so do lists and headings.

- **Link to another event:** `[[treaty-of-versailles]]` shows the event's title. `[[treaty-of-versailles|the Treaty]]` shows the words you choose. Readers click it to open that event.
- **Link to a website:** `[text](https://example.com)`. It opens in a new tab.
- **Pictures:** upload the picture into the graph's `images/` folder, then write `![A short description](../images/signing.jpg)` in an event file. In `overview.md`, write `images/signing.jpg` with no `../`. Always describe the picture in the square brackets, for people who can't see it. Pictures must be in the graph's own folder.

## Editing on GitHub

Do all of this in your repository on github.com.

- **Change an event:** open `content/<graph>/nodes/<event>.md`, click the pencil (✎), edit, then click **Commit changes** → **Commit changes**.
- **Add an event:** open the `nodes` folder, then **Add file** → **Create new file**. Type the name, for example `battle-of-the-somme.md`, write the header and text, then **Commit changes**. The quickest start is to copy the text of an existing event and change it.
- **Add pictures:** open the `images` folder, **Add file** → **Upload files**, drop the pictures in and commit.
- **Delete an event:** open its file, click the **⋯** menu → **Delete file** and commit. Remove any arrows that pointed to it, or the checker will list them.

After each commit, open the **Actions** tab. A yellow dot means it is working; a green tick means your site has been updated (after about two minutes, reload it); a red cross means something needs fixing.

You can also work on your computer, in Obsidian or any text editor, and send changes with [GitHub Desktop](https://desktop.github.com). It is the same files.

## When something goes wrong

Before it updates your site, GitHub checks every file. If it finds a mistake, **your site stays as it was**, and the run on the **Actions** tab shows a red cross.

1. Click the red run (its name is your last commit's message).
2. Scroll to the **Summary** section. It lists every problem with the file, the line and what to do.
3. Fix them in your files and commit. The check runs again.

Problems come in two kinds:

- ❌ **Error:** the site won't update until you fix it.
- ⚠️ **Warning:** the site updates, but something probably isn't what you meant.

Some you may see:

| The checker says | What to do |
| --- | --- |
| `date: June 1919` isn't a date this app understands. Try `1919-06`. | Write the date as it suggests. |
| `leads_to` points to `weimar-hyperinflaton`, which doesn't exist. Did you mean `weimar-hyperinflation`? | A typo in an id. Use the suggestion, or the exact file name without `.md`. |
| `category: politcal` isn't defined in overview.md. | Fix the spelling, or add the category to `overview.md`. |
| `color: #b03a2e` is read as a comment. | Put the color in quotes: `"#b03a2e"`. |
| The header block … has a formatting problem on line 6. | Look at that line: a colon in a value (put it in quotes), a tab, or a line indented wrongly. |
| `catgory` isn't a field this app knows, so it is ignored. | A misspelled line name. Fix it. |

If the **Download the app and the checker** step fails instead, the version in `.causality-version` doesn't exist. See [Upgrading](#upgrading).

## Arranging the events

The graph places events for you, and you can change it: drag an event to move it. Events with a date only move up and down, because their sideways position is their date. Others move anywhere.

Your readers can drag too, but their changes stay in their own browser. To change what everyone sees:

1. Open your site and arrange the events. (If you used the **Time scale** slider, put it back to 100% first.)
2. Click **Download layout**, which appears at the top right once you have moved something. You get a zip file of the event files that changed, and a box that explains the next step.
3. Unzip it. On GitHub, open your graph's `nodes` folder, click **Add file** → **Upload files**, drag the unzipped files in, and commit. They replace the old versions, and only their `position:` lines are different.

**Reset layout**, next to it, puts the events back where the site had them. It only affects your own browser.

## Turning off the credit line

Every graph shows a small "Made with Causality." link in the bottom right corner. To remove it, add this line to the header of `overview.md`:

```markdown
watermark: false
```

Put it between the `---` lines, with the other lines (`yes`/`no` and `on`/`off` also work). To show it again, delete the line or write `watermark: true`. The template's example has the line there, ready to switch on as a comment (`# watermark: false`).

## Upgrading

Your site uses the version of Causality named in the file `.causality-version` at the top of your repository (for example `v0.1.0`). It never changes unless you change it, so new releases don't alter your site on their own.

To upgrade:

1. Look at the releases at <https://github.com/soldierdonkey/causality/releases> and note the newest version, for example `v0.2.0`.
2. Open `.causality-version` on GitHub, click the pencil, replace the text with that version, and commit.
3. Open the **Actions** tab and see whether the check passes. An upgrade may change the format of the files. If so, the checker lists what to change, with the file and line.

If an upgrade breaks something you can't fix, put the old version back in `.causality-version`.

## Getting help

If you're stuck, [open an issue](https://github.com/soldierdonkey/causality/issues) and paste the text of the checker's message.
