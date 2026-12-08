# Vision

Why this exists and who it is for. Design decisions are in [decisions.md](decisions.md), and the plan for building it is in [roadmap.md](roadmap.md).

## The problem

Historical causation is usually taught as a list ("the four causes of WWI") or as prose. Neither shows the *structure*:
- causes have causes of their own;
- one event feeds several outcomes;
- long-term conditions combine with short-term triggers.

General drawing tools such as Google Drawings and Canva break down once a diagram has dozens of events, dates, and supporting text.

## What it is

A reusable web app that turns a folder of Markdown files into an interactive **timeline graph**:
- Each event is a node and each connection is a directed arrow.
- Time runs left to right.
- Readers open a node to read about it, and follow arrows from event to event.

The main use is causal ("What caused World War II?", "What caused the Civil War?"). The same format fits sequences and campaigns, such as the battles of WWII; each graph can rename its relationship ([data-map](data-map.md#overviewmd)).

**Causation is contested.** An arrow can look more certain than the history behind it. Several features exist so a graph can show that uncertainty:
- edge labels say *how* one event led to another;
- `strength` says how much it did;
- sources on nodes give the evidence;
- the thesis in the sidebar frames the whole graph as an argument, not a fact.

## Who it is for

| Audience | Use | Example |
| --- | --- | --- |
| **Students** making a graded project | Build a visualization too large or detailed for Google Drawings or Canva, and publish it as a link | A student maps the battles of WWII as a dated, linked graph with a short write-up per battle |
| **Professors** grading those projects | Open the link and explore. The thesis is in the sidebar; the evidence is in the nodes and their sources. | Grading the student's WWII graph |
| **Teachers** assigning asynchronous learning | Publish a graph and assign it as homework | Students explore "What caused the Civil War?" before the first lecture on it |

**Authors are non-programmers.** They write Markdown and publish through GitHub Pages ([publishing](features/publishing.md)). They never install Rust and never touch app code. Other hosting options come much later.

## Current scope

Milestones M0–M6 serve **one specific assignment**. The project continues after it, and the design stays reusable for any topic.

The assignment's topic isn't known yet. The plan targets a **dated causal graph of about 20 major and 30 minor nodes**, with a **paragraph-length thesis** and **sources** on the nodes.

## Success looks like

1. A non-programmer can build and publish a graph of 20–200 nodes using only Markdown and the GitHub website.
2. A professor opening the link understands within about 30 seconds what the graph argues (from the thesis in the sidebar) and how to explore it.
3. Moving around feels spatial: opening a node feels like zooming *into* the map, not leaving it.

## Non-goals (for now)

- In-app editing. The viewer is read-only.
- Guided tours (deferred).
- Phone and tablet layouts. The app targets desktop.
- Hosting other than GitHub Pages.
- Nodes shared across graphs. Each graph is self-contained.
- Typed edges, and sources on edges.
- Automatic causal inference.

Ideas for after the assignment are listed in [roadmap.md](roadmap.md#later).
