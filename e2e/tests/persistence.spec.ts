// The saved layout: it survives a reload, Reset layout forgets it, and
// Download layout gives the changed files.
// Scenarios: docs/features/persistence.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { asleep, dragNode, node, nodes, openGraph, overlapping, settled } from './hooks';
import { unzip } from './zip';

const stored = (page: Page, graph: string) =>
  page.evaluate((key) => JSON.parse(localStorage.getItem(key) ?? 'null'), `cg:layout:${graph}`);
const world = async (page: Page) => Object.fromEntries((await nodes(page)).map((n) => [n.id, [n.wx, n.wy]]));

test('drag, reload, persists, reset', async ({ page }) => {
  const graph = '_feature-test-undated';
  const toolbar = page.getByRole('toolbar', { name: 'Layout' });
  await openGraph(page, graph);
  await expect(toolbar).toHaveCount(0);
  const opened = await world(page);

  await dragNode(page, 'start-here', -90, -90);
  await expect(toolbar).toBeVisible();
  const dragged = await world(page);
  expect(dragged['start-here']).not.toEqual(opened['start-here']);
  // Exactly what moved is stored (the dragged node and any it displaced), in cells.
  const moved = Object.entries(dragged).filter(([id, [x, y]]) => x !== opened[id][0] || y !== opened[id][1]);
  expect(await stored(page, graph)).toEqual({
    version: 1,
    anchors: Object.fromEntries(moved.map(([id, [x, y]]) => [id, { x: x / 40, y: y / 28 }])),
  });
  expect(moved.length).toBeLessThan(Object.keys(opened).length);

  await openGraph(page, graph);
  expect(await asleep(page)).toBe(true);
  expect(await world(page)).toEqual(dragged);
  await expect(toolbar).toBeVisible();

  await page.getByRole('button', { name: 'Reset layout' }).click();
  await settled(page);
  expect(await world(page)).toEqual(opened);
  await expect(toolbar).toHaveCount(0);
  expect(await stored(page, graph)).toBeNull();
});

test('a dated node is saved as a row, and a displaced neighbour with it', async ({ page }) => {
  const graph = '_feature-test';
  await openGraph(page, graph);
  const from = await node(page, 'mutual-a');
  const to = await node(page, 'mutual-b');
  await dragNode(page, 'mutual-a', 0, to.y - from.y);
  const { anchors } = await stored(page, graph);
  expect(anchors['mutual-a']).toEqual({ y: to.wy / 28 });
  expect(anchors['mutual-b']).toBeTruthy();
  expect(anchors['mutual-b'].x).toBeUndefined();
  const dragged = await world(page);

  await openGraph(page, graph);
  expect(await world(page)).toEqual(dragged);
  expect(overlapping(await nodes(page))).toEqual([]);
});

/** A file's lines, with their endings, without the `position` line. */
const otherLines = (text: string) => text.split(/(?<=\n)/).filter((l) => !l.startsWith('position:'));

for (const [graph, dragged] of [
  ['_feature-test', 'first-event'],
  ['_feature-test-undated', 'start-here'],
]) {
  test(`${graph}: the download's files differ only in their position line`, async ({ page, request }) => {
    await openGraph(page, graph);
    await dragNode(page, dragged, 0, 90);
    const [download] = await Promise.all([
      page.waitForEvent('download'),
      page.getByRole('button', { name: 'Download layout' }).click(),
    ]);
    expect(download.suggestedFilename()).toBe(`${graph}-layout.zip`);
    const zip = unzip(await readFile(await download.path()));
    const layout = JSON.parse(zip.get('layout.json')!.toString('utf8'));
    expect(layout.version).toBe(1);

    const bundle = await (await request.get(`/graphs/${graph}.json`)).json();
    const drawn = Object.fromEntries((await nodes(page)).map((n) => [n.id, n]));
    const content = join(test.info().config.rootDir, '..', '..', 'content', graph);
    const expected: string[] = [];
    for (const n of bundle.nodes as { id: string; source_path: string; position: { x: number | null; y: number } | null; date: unknown }[]) {
      // Every node whose place on screen isn't what its file says.
      const x = bundle.timeline && n.date ? null : drawn[n.id].wx / 40;
      const y = drawn[n.id].wy / 28;
      if (n.position && n.position.x === x && n.position.y === y) continue;
      expected.push(n.source_path);
      expect(layout.anchors[n.id], n.id).toEqual(x === null ? { y } : { x, y });
      const original = await readFile(join(content, n.source_path), 'utf8');
      const written = zip.get(n.source_path)!.toString('utf8');
      expect(otherLines(written), n.id).toEqual(otherLines(original));
      const line = written.split(/\r?\n/).filter((l) => l.startsWith('position:'));
      expect(line, n.id).toEqual([x === null ? `position: { y: ${y} }` : `position: { x: ${x}, y: ${y} }`]);
    }
    expect([...zip.keys()].sort()).toEqual([...expected, 'layout.json'].sort());
    expect(Object.keys(layout.anchors)).toHaveLength(expected.length);
    // The dragged node and nodes that were only auto-placed are both there,
    // and nodes already where their file puts them aren't.
    expect(expected).toContain(`nodes/${dragged}.md`);
    expect(bundle.nodes.some((n: { source_path: string; position: unknown }) => !n.position && expected.includes(n.source_path))).toBe(true);
    expect(expected.length).toBeLessThan(bundle.nodes.length);

    const dialog = page.getByRole('dialog');
    await expect(dialog).toContainText(`content/${graph}/nodes/`);
    await expect(dialog).toContainText(`${expected.length} node files`);
    await dialog.getByRole('button', { name: 'Close' }).click();
    await expect(dialog).toHaveCount(0);
    // It can be opened again.
    await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download layout' }).click()]);
    await expect(dialog).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
  });
}
