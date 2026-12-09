// The sidebar: thesis, essay, collapse, and the canvas beside it.
// Scenarios: docs/features/sidebar.md, Tests.
import { expect, test } from '@playwright/test';
import { bundle, camera, canvasLeft, center, node, nodes, openGraph, overlapping, overlayPhase, panel, sidebar } from './hooks';

const SIDEBAR_WIDTH = 340;

test('the sidebar shows the title, thesis and essay of overview.md', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  await expect(sidebar(page)).toBeVisible();
  await expect(page.locator('.sidebar-title')).toHaveText('Feature test');
  await expect(page.locator('.sidebar-thesis')).toContainText('A test graph that uses every feature of the format');
  // Emphasis in the thesis is rendered, and set upright against the italic thesis.
  const emphasis = page.locator('.sidebar-thesis em');
  await expect(emphasis).toHaveText('every');
  await expect(emphasis).toHaveCSS('font-style', 'normal');
  const essay = page.locator('.sidebar-essay');
  await expect(essay).toContainText('This graph is for contributors and the end-to-end tests.');
  // The essay's image loads.
  const image = essay.locator('img');
  await expect(image).toHaveCount(1);
  await expect.poll(() => image.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth)).toBeGreaterThan(0);
});

test('the canvas fills the area to the right of the sidebar', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const box = (await page.locator('canvas.graph-canvas').boundingBox())!;
  expect(box.x).toBe(SIDEBAR_WIDTH);
  expect(box.width).toBe(1280 - SIDEBAR_WIDTH);
  expect(box.height).toBe(800);
  expect((await sidebar(page).boundingBox())!.width).toBe(SIDEBAR_WIDTH);
});

test('a wiki link in the essay opens the node', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  await page.locator('.sidebar-essay a.wiki-link[data-node="first-event"]').click();
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('First event');
  // The overlay sits over the canvas area: the sidebar stays beside it.
  const box = (await panel(page).boundingBox())!;
  expect(box.x).toBe(SIDEBAR_WIDTH + 96);
  expect(box.x + box.width).toBe(1280 - 96);
  await expect(sidebar(page)).toBeVisible();
  // Esc closes it.
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
});

test('collapsing keeps the nodes where they are, and is remembered', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const where = async () => {
    const left = await canvasLeft(page);
    const n = await node(page, 'first-event');
    return { x: left + n.x, y: n.y, w: n.w };
  };
  const before = await where();
  expect(before.x).toBeGreaterThan(SIDEBAR_WIDTH);

  await page.getByRole('button', { name: 'Collapse the sidebar' }).click();
  await expect(sidebar(page)).toBeHidden();
  const tab = page.locator('.sidebar-tab');
  await expect(tab).toBeVisible();
  await expect.poll(() => canvasLeft(page)).toBe(0);
  expect((await page.locator('canvas.graph-canvas').boundingBox())!.width).toBe(1280);
  await expect.poll(async () => (await where()).x).toBeCloseTo(before.x, 0);
  expect(await page.evaluate(() => localStorage.getItem('cg.sidebar.open'))).toBe('false');

  // Remembered across a reload.
  await page.reload();
  await page.waitForFunction(() => window.__cgTest?.ready() === true);
  await expect(sidebar(page)).toBeHidden();
  await expect(tab).toBeVisible();

  // Expanding keeps the nodes where they are, and is remembered too.
  const collapsed = await where();
  await tab.click();
  await expect(sidebar(page)).toBeVisible();
  await expect.poll(() => canvasLeft(page)).toBe(SIDEBAR_WIDTH);
  await expect.poll(async () => (await where()).x).toBeCloseTo(collapsed.x, 0);
  expect((await where()).y).toBeCloseTo(collapsed.y, 0);
  expect(await page.evaluate(() => localStorage.getItem('cg.sidebar.open'))).toBe('true');
  await page.reload();
  await page.waitForFunction(() => window.__cgTest?.ready() === true);
  await expect(sidebar(page)).toBeVisible();
});

test('the canvas still takes clicks at the right place beside the sidebar', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const n = (await nodes(page)).find((n) => n.id === 'first-event')!;
  const left = await canvasLeft(page);
  const at = center(n);
  await page.mouse.click(left + at.x, at.y);
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('First event');
  // The node is centered in the canvas area, not in the window.
  const after = center(await node(page, 'first-event'));
  expect(after.x).toBeCloseTo((1280 - SIDEBAR_WIDTH) / 2, 0);
});

test('a graph without dates has no date range', async ({ page }) => {
  await openGraph(page, '_feature-test-undated', '', { sidebar: true });
  await expect(page.locator('.sidebar-title')).toHaveText('Feature test (undated)');
  await expect(page.locator('.filter-dates')).toHaveCount(0);
});

test('the published assignment graph has the shape the assignment asks for', async ({ page }) => {
  await openGraph(page, 'assignment', '', { sidebar: true });
  const b = await bundle(page, 'assignment');
  // 15 major and 30 minor nodes, all dated and with sources, and a paragraph-length thesis.
  const major = b.nodes.filter((n) => n.kind === 'major').length;
  expect(major).toBe(15);
  expect(b.nodes.length - major).toBe(30);
  expect(b.nodes.every((n) => n.date)).toBe(true);
  expect(b.nodes.every((n) => n.sources.length > 0)).toBe(true);
  expect(b.overview.thesis!.length).toBeGreaterThan(400);
  await expect(page.locator('.sidebar-title')).toHaveText(b.overview.title);
  await expect(page.locator('.sidebar-thesis')).toContainText('The Civil War was caused by slavery.');
  await expect(page.locator('.index-count')).toHaveText(`(${b.nodes.length})`);
  // The essay links to the root, which opens with its sources.
  expect((await nodes(page)).length).toBe(b.nodes.length);
  await page.locator('.sidebar-essay a.wiki-link[data-node="secession-and-fort-sumter"]').click();
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('Secession and Fort Sumter');
  await expect(page.locator('.overlay-sources li')).toHaveCount(2);
  await expect(page.locator('.overlay-sources a').first()).toHaveAttribute('href', /^https:\/\/www\.youtube\.com\//);
});

test('the time scale can be compacted, and put back', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const slider = page.getByLabel('Time scale, as a percentage of the full width');
  await expect(page.getByRole('button', { name: 'Full width' })).toBeHidden();
  const gap = async () => {
    const all = await nodes(page);
    const x = (id: string) => all.find((n) => n.id === id)!.wx;
    return x('month-precision') - x('first-event');
  };
  const before = await gap();
  const cam = await camera(page);
  expect(before).toBeGreaterThan(50);

  await slider.fill('25');
  await expect.poll(gap).toBeCloseTo(before * 0.25, 0);
  await expect(page.getByRole('button', { name: 'Full width' })).toBeVisible();
  // Closer in time, but still never on top of each other.
  expect(overlapping(await nodes(page))).toEqual([]);
  // The view keeps looking at the same date: first-event stays where it was on screen.
  const after = await camera(page);
  expect(after.scale).toBe(cam.scale);
  const first = await node(page, 'first-event');
  expect(Math.abs(first.wx - after.x)).toBeLessThan(1000); // same date, so still in the middle of the view
  // Opening still works on the compacted graph.
  const left = await canvasLeft(page);
  await page.mouse.click(left + center(first).x, center(first).y);
  await overlayPhase(page, 'open');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');

  await page.getByRole('button', { name: 'Full width' }).click();
  await expect.poll(gap).toBeCloseTo(before, 0);
  await expect(slider).toHaveValue('100');
});

test('command-scroll moves the time-scale slider', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const slider = page.getByLabel('Time scale, as a percentage of the full width');
  await expect(slider).toHaveValue('100');
  await page.mouse.move((await canvasLeft(page)) + 400, 400);
  await page.keyboard.down('Meta');
  await page.mouse.wheel(0, 400);
  await page.keyboard.up('Meta');
  await expect.poll(async () => +(await slider.inputValue())).toBeLessThan(100);
  await expect(page.getByRole('button', { name: 'Full width' })).toBeVisible();
});

test('a graph without dates has no time scale', async ({ page }) => {
  await openGraph(page, '_feature-test-undated', '', { sidebar: true });
  await expect(page.getByLabel('Time scale, as a percentage of the full width')).toHaveCount(0);
});
