// Dragging nodes: the drop rule, dated nodes locked to their date, click vs.
// drag, and rest. Scenarios: docs/features/layout.md, Tests.
import { expect, test } from '@playwright/test';
import { asleep, camera, center, dragNode, frames, node, nodes, openGraph, overlapping, overlayPhase, settled } from './hooks';

for (const graph of ['_feature-test', '_feature-test-undated', '_stress']) {
  test(`${graph}: opens at rest with nothing overlapping`, async ({ page }) => {
    await openGraph(page, graph);
    expect(await asleep(page)).toBe(true);
    expect(overlapping(await nodes(page))).toEqual([]);
  });
}

test('free mode: a node is dragged on both axes and snaps to the grid', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const before = await node(page, 'start-here');
  const { scale } = await camera(page);
  await dragNode(page, 'start-here', -150 * scale, -150 * scale);
  const after = await node(page, 'start-here');
  expect(Math.abs(after.wx - (before.wx - 150))).toBeLessThanOrEqual(20);
  expect(Math.abs(after.wy - (before.wy - 150))).toBeLessThanOrEqual(14);
  expect(after.wx % 40).toBeCloseTo(0, 3);
  expect(after.wy % 28).toBeCloseTo(0, 3);
  expect(overlapping(await nodes(page))).toEqual([]);
  // The camera didn't pan, and an idle page draws nothing again.
  const idle = await frames(page);
  await page.waitForTimeout(500);
  expect(await frames(page)).toBe(idle);
});

test('the dropped node wins and the node under it moves', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const target = await node(page, 'mutual-b');
  const from = center(await node(page, 'mutual-a'));
  const to = center(target);
  await dragNode(page, 'mutual-a', to.x - from.x, to.y - from.y);
  const [a, b] = [await node(page, 'mutual-a'), await node(page, 'mutual-b')];
  expect([a.wx, a.wy]).toEqual([target.wx, target.wy]);
  expect([b.wx, b.wy]).not.toEqual([target.wx, target.wy]);
  expect(overlapping(await nodes(page))).toEqual([]);
});

test('a dated node only moves vertically', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await node(page, 'first-event');
  await dragNode(page, 'first-event', 200, 120);
  const after = await node(page, 'first-event');
  expect(after.wx).toBe(before.wx);
  expect(after.wy).toBeGreaterThan(before.wy + 50);
  expect(overlapping(await nodes(page))).toEqual([]);
});

test('a press that barely moves is a click: no node moves, and the node opens', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const before = await nodes(page);
  await dragNode(page, 'start-here', 2, 2);
  await settled(page);
  // The click opens the node's overlay (docs/features/viewer.md); the layout is untouched.
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('Start here');
  expect(await nodes(page).then((all) => all.map((n) => [n.id, n.wx, n.wy]))).toEqual(
    before.map((n) => [n.id, n.wx, n.wy]),
  );
  await expect(page.locator('.layout-toolbar')).toHaveCount(0); // nothing was saved
});
