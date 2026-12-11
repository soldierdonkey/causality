// The graph loads and is drawn; the camera, hover, tooltips, the ruler and
// on-demand redraw work. Scenarios: docs/features/app-shell.md and renderer.md, Tests.
import { expect, test } from '@playwright/test';
import { camera, center, edges, frames, node, nodes, onScreen, openGraph } from './hooks';

for (const graph of ['_feature-test', '_feature-test-undated', '_stress']) {
  test(`${graph}: every node and edge of the bundle is drawn`, async ({ page, request }) => {
    await openGraph(page, graph);
    const bundle = await (await request.get(`/graphs/${graph}.json`)).json();
    const drawn = await nodes(page);
    expect(drawn.length).toBe(bundle.nodes.length);
    expect(drawn.map((n) => n.id).sort()).toEqual(bundle.nodes.map((n: { id: string }) => n.id).sort());
    expect((await edges(page)).length).toBe(bundle.edges.length);
  });
}

test('without a hash, the first visible graph is shown', async ({ page, request }) => {
  const index = await (await request.get('/graphs/index.json')).json();
  const first = index.graphs.find((g: { hidden: boolean }) => !g.hidden) ?? index.graphs[0];
  const bundle = await (await request.get(`/graphs/${first.id}.json`)).json();
  if (bundle.nodes.length === 0) {
    // An empty graph draws no frame with nodes; check only that it loads without an error.
    await page.goto('/');
    await expect(page.locator('.canvas-error')).toHaveCount(0);
    return;
  }
  await openGraph(page);
  expect((await nodes(page)).length).toBe(bundle.nodes.length);
});

test('an unknown graph shows a message', async ({ page }) => {
  await page.goto('/#/no-such-graph');
  await expect(page.locator('.canvas-error')).toContainText('no-such-graph');
});

test('drag pans and the wheel zooms at the cursor', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const before = await camera(page);
  // Drag from empty space at the bottom of the canvas.
  await page.mouse.move(900, 750);
  await page.mouse.down();
  await page.mouse.move(800, 700, { steps: 5 });
  await page.mouse.up();
  const panned = await camera(page);
  expect(panned.scale).toBe(before.scale);
  expect(panned.x).toBeCloseTo(before.x + 100 / before.scale, 1);
  expect(panned.y).toBeCloseTo(before.y + 50 / before.scale, 1);

  const target = onScreen(await nodes(page))[0];
  const at = center(target);
  await page.mouse.move(at.x, at.y);
  await page.mouse.wheel(0, -300);
  await expect.poll(async () => (await camera(page)).scale).toBeGreaterThan(panned.scale);
  // The node under the cursor stays under it.
  const after = (await nodes(page)).find((n) => n.id === target.id)!;
  expect(center(after).x).toBeCloseTo(at.x, 0);
  expect(center(after).y).toBeCloseTo(at.y, 0);
});

test('command-scroll compresses the timeline instead of zooming, around the date under the pointer', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const x = async (id: string) => (await node(page, id)).wx;
  const gap = async () => (await x('month-precision')) - (await x('first-event'));
  const before = await camera(page);
  const gap0 = await gap();
  const first = await node(page, 'first-event');
  const at = center(first);
  await page.mouse.move(at.x, at.y);

  await page.keyboard.down('Meta');
  await page.mouse.wheel(0, 300);
  await page.keyboard.up('Meta');
  await expect.poll(gap).toBeLessThan(gap0 * 0.8);
  const after = await camera(page);
  expect(after.scale).toBe(before.scale); // not a zoom
  // The date under the pointer stays under it.
  expect(center(await node(page, 'first-event')).x).toBeCloseTo(at.x, 0);

  // Scrolling the other way stretches it back.
  const compressed = await gap();
  await page.keyboard.down('Meta');
  await page.mouse.wheel(0, -300);
  await page.keyboard.up('Meta');
  await expect.poll(gap).toBeGreaterThan(compressed * 1.2);
});

test('command-scroll in a graph without dates zooms like the plain wheel', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const before = await camera(page);
  await page.mouse.move(640, 400);
  await page.keyboard.down('Meta');
  await page.mouse.wheel(0, -300);
  await page.keyboard.up('Meta');
  await expect.poll(async () => (await camera(page)).scale).toBeGreaterThan(before.scale);
});

test('hovering a node lights its direct neighbours and dims the rest', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const all = await nodes(page);
  const links = await edges(page);
  const hovered = onScreen(all).find((n) => links.some((e) => e.source === n.id || e.target === n.id))!;
  const at = center(hovered);
  await page.mouse.move(at.x, at.y);
  await expect.poll(async () => (await nodes(page)).find((n) => n.id === hovered.id)!.emphasis).toBe('hovered');
  const neighbours = new Set(
    links.flatMap((e) => (e.source === hovered.id ? [e.target] : e.target === hovered.id ? [e.source] : [])),
  );
  for (const n of await nodes(page)) {
    if (n.id === hovered.id) continue;
    expect(n.emphasis, n.id).toBe(neighbours.has(n.id) ? 'lit' : 'dimmed');
  }
  for (const e of await edges(page)) {
    if (e.source === hovered.id || e.target === hovered.id) expect(e.emphasis).toBe('lit');
  }
  // Leaving the canvas clears it.
  await page.mouse.move(640, 799);
  await page.dispatchEvent('canvas.graph-canvas', 'pointerleave');
  await expect.poll(async () => (await nodes(page)).every((n) => n.emphasis === 'normal')).toBe(true);
});

test('a cut-off title and an edge label appear as tooltips', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  const long = (await nodes(page)).find((n) => n.truncated)!;
  expect(long).toBeTruthy();
  await page.mouse.move(center(long).x, center(long).y);
  await expect(page.locator('.tooltip')).toHaveText(long.title);

  const short = onScreen(await nodes(page)).find((n) => !n.truncated && n.kind === 'major')!;
  await page.mouse.move(center(short).x, center(short).y);
  await page.waitForTimeout(600);
  await expect(page.locator('.tooltip')).toHaveCount(0);

  // An edge whose midpoint no node covers (a node would win the hover).
  const boxes = await nodes(page);
  const edge = (await edges(page)).find(
    (e) =>
      e.x !== null && e.x > 0 && e.x < 1280 && e.y! > 40 && e.y! < 800 &&
      !boxes.some((n) => e.x! >= n.x && e.x! <= n.x + n.w && e.y! >= n.y && e.y! <= n.y + n.h),
  )!;
  await page.mouse.move(edge.x!, edge.y!);
  await expect(page.locator('.tooltip')).toBeVisible();
});

test('dated graphs have a time ruler; undated ones do not', async ({ page }) => {
  await openGraph(page, '_stress');
  await expect(page.locator('.ruler .tick').first()).toBeVisible();
  await openGraph(page, '_feature-test-undated');
  await expect(page.locator('.ruler')).toBeHidden();
});

test('nothing is drawn while nothing changes', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await page.waitForTimeout(500);
  const idle = await frames(page);
  await page.waitForTimeout(1000);
  expect(await frames(page)).toBe(idle);
  await page.mouse.move(5, 795);
  await page.mouse.wheel(0, 100);
  await expect.poll(() => frames(page)).toBeGreaterThan(idle);
});

test('the graph comes back after the WebGL context is lost', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await frames(page);
  await page.evaluate(() => {
    const gl = document.querySelector<HTMLCanvasElement>('canvas.graph-canvas')!.getContext('webgl2')!;
    const ext = gl.getExtension('WEBGL_lose_context')!;
    ext.loseContext();
    setTimeout(() => ext.restoreContext(), 200);
  });
  await expect.poll(() => frames(page), { timeout: 10_000 }).toBeGreaterThan(before);
  expect((await nodes(page)).length).toBeGreaterThan(0);
});

test('?debug shows the frame readout', async ({ page }) => {
  await openGraph(page, '_feature-test', '?debug');
  await page.mouse.move(5, 795);
  for (let i = 0; i < 10; i++) await page.mouse.wheel(0, 20);
  await expect(page.locator('.fps')).toContainText('fps');
});

test('the watermark sits in the canvas area\'s bottom right and links to the project', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const mark = page.locator('.watermark');
  const link = mark.getByRole('link', { name: 'Made with Causality.' });
  await expect(link).toHaveAttribute('href', 'https://github.com/soldierdonkey/causality');
  await expect(link).toHaveAttribute('target', '_blank');
  const [m, area] = await Promise.all([mark.boundingBox(), page.locator('.canvas-area').boundingBox()]);
  expect(m!.x + m!.width).toBeGreaterThan(area!.x + area!.width - 24);
  expect(m!.y + m!.height).toBeGreaterThan(area!.y + area!.height - 24);
  // Only the link takes the pointer; the rest of the box lets it through to the canvas.
  expect(await mark.evaluate((el) => getComputedStyle(el).pointerEvents)).toBe('none');
  expect(await link.evaluate((el) => getComputedStyle(el).pointerEvents)).toBe('auto');
});

test('`watermark: false` in overview.md removes the watermark', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  await expect(page.locator('.watermark')).toHaveCount(0);
});
