// The saved layout: it survives a reload, and Reset layout forgets it.
// Scenarios: docs/features/persistence.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import { asleep, dragNode, node, nodes, openGraph, overlapping, settled } from './hooks';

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
