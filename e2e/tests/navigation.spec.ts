// Moving between nodes: arrow clicks on the canvas, the arrow buttons in the
// overlay's margins, the lists and wiki links, and the fly-to. Scenarios:
// docs/features/navigation.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import {
  camera,
  center,
  edges,
  flying,
  landed,
  node,
  nodes,
  openGraph,
  openNode,
  overlayDialog,
  overlayPhase,
  pinned,
  type EdgeInfo,
} from './hooks';

const VIEWPORT = { width: 1280, height: 800 };
const title = (page: Page) => page.locator('#overlay-title');
const column = (page: Page, side: 'causes' | 'effects') => page.locator(`.overlay-arrow-column[data-side="${side}"]`);
const arrowButtons = (page: Page, side: 'causes' | 'effects') => column(page, side).locator('.overlay-arrow');

/** An arrow whose midpoint is on screen and not under a node, so the pointer can reach it. */
async function clickableEdge(page: Page): Promise<EdgeInfo> {
  const boxes = await nodes(page);
  const edge = (await edges(page)).find(
    (e) =>
      e.x !== null &&
      e.x > 30 && e.x < VIEWPORT.width - 30 && e.y! > 60 && e.y! < VIEWPORT.height - 30 &&
      !boxes.some((n) => e.x! >= n.x - 4 && e.x! <= n.x + n.w + 4 && e.y! >= n.y - 4 && e.y! <= n.y + n.h + 4),
  );
  expect(edge, 'an arrow to click').toBeTruthy();
  return edge!;
}

/** A point on the canvas with nothing under it. */
async function emptySpot(page: Page): Promise<{ x: number; y: number }> {
  for (let y = 780; y > 100; y -= 70) {
    for (let x = 20; x < VIEWPORT.width; x += 90) {
      await page.mouse.move(x, y);
      if ((await page.evaluate(() => window.__cgTest!.hovered())) === null) return { x, y };
    }
  }
  throw new Error('no empty spot on the canvas');
}

/** Waits for the camera to centre `id` at the dive's scale, and the hop to have finished. */
async function arrivedAt(page: Page, id: string): Promise<void> {
  await landed(page);
  await expect.poll(async () => {
    const c = center(await node(page, id));
    return Math.hypot(c.x - VIEWPORT.width / 2, c.y - VIEWPORT.height / 2) < 1.5;
  }).toBe(true);
}

test('an arrow click frames both nodes and pins the arrow with its label', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  const edge = await clickableEdge(page);
  await page.mouse.click(edge.x!, edge.y!);

  // The camera flies; nothing opens.
  await expect.poll(async () => (await camera(page)).scale).not.toBe(before.scale);
  await landed(page);
  await expect(overlayDialog(page)).not.toHaveAttribute('open', '');
  expect(await pinned(page)).toEqual({ source: edge.source, target: edge.target });

  // Both nodes are on screen, within the padding.
  for (const id of [edge.source, edge.target]) {
    const n = await node(page, id);
    expect(n.x, id).toBeGreaterThanOrEqual(90);
    expect(n.y, id).toBeGreaterThanOrEqual(90);
    expect(n.x + n.w, id).toBeLessThanOrEqual(VIEWPORT.width - 90);
    expect(n.y + n.h, id).toBeLessThanOrEqual(VIEWPORT.height - 90);
  }

  // The arrow stays highlighted, its ends lit and the rest dimmed, with the pointer elsewhere.
  const away = await emptySpot(page);
  await page.mouse.move(away.x, away.y);
  const now = await edges(page);
  const pin = now.find((e) => e.source === edge.source && e.target === edge.target)!;
  expect(pin.emphasis).toBe('hovered');
  for (const n of await nodes(page)) {
    expect(n.emphasis, n.id).toBe(n.id === edge.source || n.id === edge.target ? 'lit' : 'dimmed');
  }

  // Its label is pinned at the arrow's middle.
  const label = page.locator('.edge-label');
  await expect(label).toBeVisible();
  expect(await label.innerText()).not.toBe('');
  const box = (await label.boundingBox())!;
  expect(box.x + box.width / 2).toBeCloseTo(pin.x!, 0);
  expect(box.y + box.height).toBeLessThanOrEqual(pin.y! + 1);

  // Clicking empty canvas lets go; so does opening a node.
  await page.mouse.click(away.x, away.y);
  await expect(label).toHaveCount(0);
  expect(await pinned(page)).toBeNull();
  expect((await nodes(page)).every((n) => n.emphasis === 'normal')).toBe(true);
});

test('clicking either node of a pinned arrow opens it', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const edge = await clickableEdge(page);
  await page.mouse.click(edge.x!, edge.y!);
  await landed(page);
  await expect(page.locator('.edge-label')).toBeVisible();
  const target = await node(page, edge.target);
  await page.mouse.click(center(target).x, center(target).y);
  await overlayPhase(page, 'open');
  await expect(title(page)).toHaveText(target.title);
  await expect(page.locator('.edge-label')).toHaveCount(0);
  expect(await pinned(page)).toBeNull();
});

test('dragging from an arrow pans; it does not frame the arrow', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  const edge = await clickableEdge(page);
  await page.mouse.move(edge.x!, edge.y!);
  await page.mouse.down();
  await page.mouse.move(edge.x! + 60, edge.y! + 20, { steps: 8 });
  await page.mouse.up();
  const after = await camera(page);
  expect(after.scale).toBe(before.scale);
  expect(after.x).not.toBe(before.x);
  expect(await pinned(page)).toBeNull();
  await expect(page.locator('.edge-label')).toHaveCount(0);
});

test('the first view is centered on the root, at the scale that fits the graph', async ({ page }) => {
  for (const [graph, root] of [['_feature-test', 'first-event'], ['_feature-test-undated', 'start-here']] as const) {
    await openGraph(page, graph);
    const at = center(await node(page, root));
    expect(at.x, graph).toBeCloseTo(VIEWPORT.width / 2, 0);
    expect(at.y, graph).toBeCloseTo(VIEWPORT.height / 2, 0);
    const { scale } = await camera(page);
    expect(scale, graph).toBeGreaterThanOrEqual(0.5);
    expect(scale, graph).toBeLessThanOrEqual(1);
  }
});

test('arrow buttons in the margins: causes on the left, effects on the right', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');

  await expect(arrowButtons(page, 'causes')).toHaveCount(1);
  await expect(arrowButtons(page, 'effects')).toHaveCount(1);
  await expect(arrowButtons(page, 'causes')).toContainText('Long range (whisker visible)');
  await expect(arrowButtons(page, 'effects')).toContainText('Second event');
  await expect(arrowButtons(page, 'causes').locator('.overlay-arrow-glyph')).toHaveText('←');
  await expect(arrowButtons(page, 'effects').locator('.overlay-arrow-glyph')).toHaveText('→');

  // In the margins, around the vertical middle of the panel's frame.
  const left = (await arrowButtons(page, 'causes').first().boundingBox())!;
  const right = (await arrowButtons(page, 'effects').first().boundingBox())!;
  expect(left.x + left.width).toBeLessThanOrEqual(96);
  expect(right.x).toBeGreaterThanOrEqual(VIEWPORT.width - 96);
  for (const b of [left, right]) expect(b.y + b.height / 2).toBeCloseTo((28 + 32 + 800 - 32) / 2, 0);

  // The tooltip has the full title and the edge's label, on hover and on focus.
  const tip = page.locator('.overlay-arrow-tip');
  await expect(tip).toHaveCount(0);
  await arrowButtons(page, 'causes').first().hover();
  await expect(tip).toContainText('Long range (whisker visible)');
  await expect(tip).toContainText('Defeat and the peace conference');
  await page.mouse.move(640, 400);
  await expect(tip).toHaveCount(0);
  await arrowButtons(page, 'effects').first().focus();
  await expect(tip).toContainText('Second event');
  await expect(tip).toContainText('Leads to the second event');
  await arrowButtons(page, 'effects').first().blur();
  await expect(tip).toHaveCount(0);
});

test('an arrow button opens the node at the other end, and the camera flies there', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const open = await camera(page);

  await arrowButtons(page, 'causes').first().click();
  await expect(title(page)).toHaveText('Long range (whisker visible)');
  await arrivedAt(page, 'first-world-war');
  await overlayPhase(page, 'open'); // never closed on the way
  expect((await camera(page)).scale).toBeCloseTo(open.scale, 3);
  // Its own connections: one cause, and it leads to the first event.
  await expect(arrowButtons(page, 'causes')).toHaveCount(1);
  await expect(arrowButtons(page, 'effects')).toHaveText([/First event/]);
  await expect(page.locator('.overlay-body')).toContainText('A long range');
  // The panel is back at the top, with the new node's accent and date.
  await expect(page.locator('.overlay-date')).toHaveText('1880 – 1918');

  await arrowButtons(page, 'effects').first().click();
  await expect(title(page)).toHaveText('First event');
  await arrivedAt(page, 'first-event');

  // Keyboard: Enter on a focused button.
  await arrowButtons(page, 'effects').first().focus();
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Second event');
  await arrivedAt(page, 'second-event');
});

test('the footer lists and wiki links navigate too', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const url = page.url();

  await page.locator('.overlay-connections', { hasText: 'Led to' }).getByRole('button', { name: 'Second event' }).click();
  await expect(title(page)).toHaveText('Second event');
  await arrivedAt(page, 'second-event');

  await page.locator('.overlay-connections', { hasText: 'Caused by' }).getByRole('button', { name: 'First event' }).click();
  await expect(title(page)).toHaveText('First event');
  await arrivedAt(page, 'first-event');

  // A wiki link with its own text, and a bare one that shows the title.
  const links = page.locator('.overlay-body a.wiki-link');
  await expect(links).toHaveCount(3);
  await expect(links.nth(0)).toHaveText('Second event');
  await expect(links.nth(1)).toHaveText('the long range');
  await links.nth(1).click();
  await expect(title(page)).toHaveText('Long range (whisker visible)');
  await arrivedAt(page, 'first-world-war');
  expect(page.url()).toBe(`${url.split('#')[0]}#/_feature-test/first-world-war`);

  // From the keyboard.
  await page.locator('.overlay-body a.wiki-link[data-node="mutual-a"]').focus();
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Mutual A');
  await arrivedAt(page, 'mutual-a');
  await overlayPhase(page, 'open');
});

test('you can walk across the test graph without closing the overlay', async ({ page }) => {
  test.setTimeout(120_000);
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const steps: [() => Promise<void>, string, string][] = [
    [() => arrowButtons(page, 'causes').first().click(), 'Long range (whisker visible)', 'first-world-war'],
    [() => page.locator('.overlay-body a.wiki-link[data-node="mutual-a"]').click(), 'Mutual A', 'mutual-a'],
    [() => arrowButtons(page, 'effects').first().click(), 'Mutual B', 'mutual-b'],
    [() => arrowButtons(page, 'causes').first().click(), 'Mutual A', 'mutual-a'],
    [() => page.locator('.overlay-body a.wiki-link[data-node="caesar-assassinated"]').click(), 'BCE day precision', 'caesar-assassinated'],
    [() => arrowButtons(page, 'effects').first().click(), 'BCE year, written with BCE', 'second-triumvirate'],
    [() => arrowButtons(page, 'causes').first().click(), 'BCE day precision', 'caesar-assassinated'],
    [() => page.locator('.overlay-body a.wiki-link[data-node="undated-node"]').click(), 'Undated node in a dated graph', 'undated-node'],
    [() => arrowButtons(page, 'effects').first().click(), 'Month precision', 'month-precision'],
  ];
  for (const [go, expected, id] of steps) {
    await go();
    await expect(title(page)).toHaveText(expected);
    await arrivedAt(page, id);
    await overlayPhase(page, 'open');
  }
});

test('the content cross-fades while the camera flies, and both finish together', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  await page.evaluate(() => {
    const w = window as unknown as { __samples: { opacity: number; flying: boolean; arrows: number }[] };
    w.__samples = [];
    const content = document.querySelector<HTMLElement>('.overlay-content')!;
    const arrows = document.querySelector<HTMLElement>('.overlay-arrows')!;
    new MutationObserver(() =>
      w.__samples.push({
        opacity: Number(getComputedStyle(content).opacity),
        flying: window.__cgTest!.flying(),
        arrows: Number(getComputedStyle(arrows).opacity),
      }),
    ).observe(content, { attributes: true, attributeFilter: ['style'] });
  });
  await arrowButtons(page, 'effects').first().click();
  await expect(title(page)).toHaveText('Second event');
  await landed(page);
  await expect.poll(() => page.locator('.overlay-content').evaluate((c) => (c as HTMLElement).style.opacity)).toBe('');
  const samples = await page.evaluate(() => (window as unknown as { __samples: { opacity: number; flying: boolean; arrows: number }[] }).__samples);
  expect(samples.length).toBeGreaterThan(1);
  expect(Math.min(...samples.map((s) => s.opacity))).toBeLessThan(0.7); // it faded out…
  expect(samples.some((s) => s.flying)).toBe(true); // …while the camera flew
  for (const s of samples) expect(s.arrows).toBeCloseTo(s.opacity, 1); // and the arrows with it
  expect(await page.locator('.overlay-content').evaluate((c) => getComputedStyle(c).opacity)).toBe('1');
  expect(await page.locator('.overlay-arrows').evaluate((c) => getComputedStyle(c).opacity)).toBe('1');
});

test('closing after navigating zooms out from the last node', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  await openNode(page, 'first-event');
  await arrowButtons(page, 'effects').first().click();
  await expect(title(page)).toHaveText('Second event');
  await arrivedAt(page, 'second-event');

  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  // The view is centered on the last node, at the scale the reader had.
  const after = await camera(page);
  const last = await node(page, 'second-event');
  expect(after.scale).toBeCloseTo(before.scale, 4);
  expect(after.x).toBeCloseTo(last.wx, 2);
  expect(after.y).toBeCloseTo(last.wy, 2);
  expect(await page.locator('.overlay-content').evaluate((c) => (c as HTMLElement).style.opacity)).toBe('');
  expect(await page.locator('.overlay-arrows').evaluate((c) => (c as HTMLElement).style.opacity)).toBe('');
});

test('Esc in the middle of a hop closes cleanly on the node it was heading to', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  await arrowButtons(page, 'effects').first().click();
  await expect.poll(() => flying(page)).toBe(true); // the hop has begun
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await page.evaluate(() => window.__cgTest!.flying())).toBe(false);
  const last = await node(page, 'second-event');
  const after = await camera(page);
  expect(after.x).toBeCloseTo(last.wx, 2);
  expect(after.y).toBeCloseTo(last.wy, 2);
  // Opening again works, and shows the node that was clicked.
  await openNode(page, 'second-event');
  await expect(title(page)).toHaveText('Second event');
});

test('a click in the margin between arrow buttons closes; a click on a button does not', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  await arrowButtons(page, 'effects').first().click();
  await expect(title(page)).toHaveText('Second event');
  await page.waitForTimeout(200);
  await overlayPhase(page, 'open');
  await page.mouse.click(1240, 120); // the margin, above the column
  await overlayPhase(page, 'closed');
});

test('Tab reaches the arrow buttons, and stays inside the dialog', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const seen = new Set<string>();
  for (let i = 0; i < 14; i++) {
    await page.keyboard.press('Tab');
    const focused = await page.evaluate(() => {
      const a = document.activeElement as HTMLElement | null;
      return a && a.closest('dialog.overlay') ? a.className || a.tagName : 'OUTSIDE';
    });
    seen.add(focused);
  }
  expect(seen.has('OUTSIDE')).toBe(false);
  expect(seen.has('overlay-arrow')).toBe(true);
  expect(seen.has('overlay-connection-link')).toBe(true);
});

test('reduced motion: the camera jumps and the content fades', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  await arrowButtons(page, 'effects').first().click();
  await expect(title(page)).toHaveText('Second event');
  expect(await page.evaluate(() => window.__cgTest!.flying())).toBe(false);
  await arrivedAt(page, 'second-event');
});

test('a margin column taller than the panel scrolls instead of overflowing', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 320 });
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const col = column(page, 'causes');
  const frame = { top: 28 + 32, bottom: 320 - 32 }; // below the ruler and its margin, above the bottom margin
  const geometry = () =>
    col.evaluate((el) => {
      const r = el.getBoundingClientRect();
      return { top: r.top, bottom: r.bottom, client: el.clientHeight, scroll: el.scrollHeight, overflowY: getComputedStyle(el).overflowY };
    });

  // One button fits: the column is just as tall as it, and centered.
  let g = await geometry();
  expect(g.scroll).toBe(g.client);
  expect((g.top + g.bottom) / 2).toBeCloseTo((frame.top + frame.bottom) / 2, 0);

  // Many connections (a hub): copies of the button make the column taller than the panel.
  await col.evaluate((el) => {
    const first = el.querySelector('.overlay-arrow')!;
    for (let i = 0; i < 9; i++) el.append(first.cloneNode(true));
  });
  g = await geometry();
  expect(g.overflowY).toBe('auto');
  expect(g.scroll).toBeGreaterThan(g.client);
  expect(g.top).toBeGreaterThanOrEqual(frame.top - 1);
  expect(g.bottom).toBeLessThanOrEqual(frame.bottom + 1);

  // Scrolled to the end, the last button is inside the column.
  await col.evaluate((el) => (el.scrollTop = el.scrollHeight));
  const last = (await col.locator('.overlay-arrow').last().boundingBox())!;
  const end = await geometry();
  expect(last.y + last.height).toBeLessThanOrEqual(end.bottom + 1);
  expect(last.y).toBeGreaterThanOrEqual(end.top);
});

test('a node with many connections gets a column of buttons for all of them', async ({ page }) => {
  test.setTimeout(90_000);
  await openGraph(page, '_stress');
  const links = await edges(page);
  const degree = (id: string, side: 'source' | 'target') => links.filter((e) => e[side] === id).length;
  const visible = (await nodes(page)).filter((n) => n.x > 0 && n.y > 40 && n.x + n.w < VIEWPORT.width && n.y + n.h < VIEWPORT.height && !n.pill);
  const hub = visible.sort((a, b) => degree(b.id, 'source') + degree(b.id, 'target') - degree(a.id, 'source') - degree(a.id, 'target'))[0];
  await openNode(page, hub.id);
  await expect(arrowButtons(page, 'causes')).toHaveCount(degree(hub.id, 'target'));
  await expect(arrowButtons(page, 'effects')).toHaveCount(degree(hub.id, 'source'));
  // Every button is in tab order and the columns stay within the panel's height.
  for (const side of ['causes', 'effects'] as const) {
    if ((await arrowButtons(page, side).count()) === 0) continue;
    const box = (await column(page, side).boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(31);
    expect(box.y + box.height).toBeLessThanOrEqual(VIEWPORT.height - 31);
    for (const b of await arrowButtons(page, side).all()) expect(await b.getAttribute('tabindex')).toBeNull();
  }
  // And a hop works from the first of them.
  const first = (await arrowButtons(page, 'effects').count()) > 0 ? arrowButtons(page, 'effects').first() : arrowButtons(page, 'causes').first();
  const name = await first.getAttribute('aria-label');
  await first.click();
  await expect(title(page)).not.toHaveText(hub.title);
  expect(name).toBeTruthy();
});
