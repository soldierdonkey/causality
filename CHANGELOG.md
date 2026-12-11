# Changelog

Newest first. One line per change that a reader or author would notice, starting with the feature name ([AGENTS.md](AGENTS.md) rule 6).

## Unreleased

### Features:

- publishing: `AUTHORING.md` is the guide for authors who don't program: starting from the template, the file format, editing on GitHub, reading the checker's messages, arranging events, turning off the "Made with Causality." credit with `watermark: false`, and upgrading. Releases (`v*` tags) carry the prebuilt app and `cg`; `v0.1.0` is out, and the template is `soldierdonkey/causality-template`.
- app-shell: a small "Made with Causality." credit sits in the bottom right corner of every graph and links to the project. Add `watermark: false` to `overview.md` to turn it off.
- accessibility: a few greyed and secondary texts in the sidebar (turned-off legend items, dimmed index entries, dates) are darker, so all text has at least 4.5:1 contrast.
- layout: with reduced motion set, a dropped node and its neighbours, and Reset layout, put every node in place at once instead of gliding.
- renderer: titles on major nodes are readable on any category color: white, or near-black where white wouldn't reach 4.5:1 contrast. Mid-tone blues and ambers now have dark titles.
- content-model: `cg check` warns when a category color (or a node's own `color`) is hard to see against the page background, under 3:1, and suggests a darker color of the same hue. The color is still drawn as you wrote it. The default grey for nodes with no color is a little darker.
- sidebar: the thesis in `overview.md` can use `*italics*` (shown upright, since the thesis is italic), `**bold**`, links and `[[wiki links]]`.
- app-shell: **Command-scroll** over a dated graph compresses the timeline instead of zooming (scroll the other way to stretch it back), keeping the date under the pointer in place; the sidebar's time-scale slider follows. In a graph with no dates it zooms like the wheel.
- sidebar: a **Time scale** slider compacts the timeline's horizontal scale (down to 3%), so many more events fit on screen at once; events that end up close in time stack on more rows. **Download layout** asks you to set it back to 100% first.
- sidebar: a panel beside the graph shows its title, thesis (the argument, set off at the top) and essay, a legend, the filters and an index of every event. Collapse it to a tab with ‹, and the graph stays where it is; the choice is remembered in your browser.
- sidebar: the index lists every event, in date order in a dated graph (undated events last) and alphabetically otherwise. Type to search by title; use the arrow keys, Home and End to move through the list, and Enter to open an event. Focusing an entry lights its event on the map and, if it is off-screen, pans it into view without changing the zoom. Closing an event returns focus to the entry you opened it from. This is the keyboard-only way to reach every event.
- filters: grey out events by category (checkboxes, or a click on the legend), by kind (major or minor) and by date range (a two-handle slider), and arrows below a chosen strength. Greyed events and arrows stay where they are and still open. **Reset filters** puts everything back.
- navigation: every event has an address (`#/<graph>/<event>`). A shared link opens that event, the Back and Forward buttons walk through what you have opened, and a link to an event that isn't there opens the graph with a notice.
- app-shell: the address `#/` shows a list of graphs (test graphs only with `?debug`); with just one graph it goes straight to it.
- publishing: the assignment graph traces the causes of the American Civil War: 45 dated events (15 major, 30 minor) from the Louisiana Purchase to Fort Sumter, with a thesis, a reading guide, six categories and two sources on every event. Each arrow is weak, moderate or strong, so the strength filter can hide the looser links.
- viewer: an open event now covers the graph's area, so the sidebar stays visible beside it.
- navigation: click an arrow on the map and the view flies to show both of its events; the arrow stays highlighted with its label shown until you click elsewhere. Click either event to open it.
- navigation: with an event open, arrow buttons in the side margins (causes on the left, effects on the right) take you to the connected events, and so do the "Caused by" / "Led to" items and `[[wiki links]]` in the text. The text cross-fades while the view flies to the new event; you can walk the whole graph without closing the event. Closing zooms out from the last event you reached. Hover or focus a button for the full title and the arrow's label.
- navigation: when `overview.md` names a `root`, the graph opens centered on it.
- viewer: in a graph with dates, the time ruler stays along the top while an event is open, and its date marks rescale as the view dives in, so the jump reads as a jump through time. The panel starts below it.
- viewer: click an event to read it. The view zooms into the event while a panel grows out of its box; Esc, ✕ or a click beside the panel zooms back out. The panel shows the title, date, category, text, images, sources, and the events that led to it and followed from it. With reduced motion set, it only fades in.
- viewer: in an event's text, only `http`, `https` and `mailto` links work (they open in a new tab); other links and raw HTML show as plain text, and `[[wiki links]]` show their text or the event's title (and open the event, see navigation).
- layout: events that have no date, in a dated graph, start as close as possible to the middle of the events they are connected to.
- layout: dragging an event across others now passes through them instead of shoving them in a chain, and events still never stay on top of each other.
- persistence: **Download layout** gives authors a zip of their node files with the layout written into them (only the `position` lines differ), with steps for uploading it to GitHub.
- cli: `cg apply-layout layout.json content/<graph>` writes a downloaded layout into a graph's files, changing only their `position` lines.
- persistence: the way you arrange a graph is remembered in your browser, and **Reset layout** (top right) puts it back. It never changes the published graph.
- layout: drag events to rearrange them. Dated events move only up and down; others move freely and snap to an invisible grid. Neighbours get out of the way, and the event you drop stays where you put it.
- renderer: event boxes are slightly smaller (152×48), so events stacked on neighbouring rows keep a gap between them.
- layout: events without a position are placed near their causes and effects, and no two events overlap. `cg check` warns when two written positions collide and says which one will move.
- layout: the time scale is chosen from the busiest stretch of the timeline, so crowded years get more room.
- app-shell: dated graphs show a time ruler along the top, with faint lines down the canvas. Its marks go from millennia down to months as you zoom in.
- renderer: zoomed far out, minor events shrink to plain colored pills without titles, so the main events stay readable; their full title appears when you rest the pointer on one.
- app-shell: hovering an event highlights it with its direct causes and effects and fades the rest. Resting on an event whose title was cut short, or on an arrow, shows its full title or the arrow's label.
- renderer: causes are joined to their effects by curved arrows: dashed for weak links, thicker for strong ones. Arrows between the same two events in both directions curve apart.
- renderer: an event with a date range shows a faint bar with end caps, `|----[event]----|`, from its start to its end.
- renderer: node titles are drawn inside their boxes in Source Sans 3: bold for major nodes, regular for minor ones, wrapped to two lines and ending with "…" when too long.
- renderer: drag to pan the graph, and zoom with the mouse wheel or a trackpad pinch; zoom follows the cursor. The graph opens framed on screen.
- app-shell: the app shows the graph named in the address (`#/<graph>`), or the first graph, instead of a single box.
- cli: `cg bundle` turns every graph into the JSON the app reads, copies the images the text refers to, and refuses to bundle anything while a graph has errors.
- cli: `cg check` lists each problem in a graph with its file, line and a plain-English message, often with a suggested fix ("Did you mean `weimar-hyperinflation`?"). With `--format github` the problems appear on the files in GitHub and as a readable table on the workflow run page.
- publishing: every push to `main` deploys the app to GitHub Pages (<https://soldierdonkey.github.io/causality/>).
- app-shell: the app opens as a full-window canvas, sharp on high-DPI screens.
- renderer: node boxes are drawn as sharp rounded rectangles with WebGL2: major nodes filled with their category color, minor nodes pale with a colored border, and the root node outlined with a soft glow.
- Created a comprehensive worked example with a real, human-written argument.

### Fixes:

- app-shell: the graph comes back by itself if the browser resets the graphics card's context, instead of staying blank.
### Removed:
