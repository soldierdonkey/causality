// The sidebar's index: order, search, keyboard, and what focus does on the
// canvas. Scenarios: docs/features/sidebar.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import { bundle, camera, canvasLeft, indexEntries, landed, node, nodes, openGraph, overlayPhase } from './hooks';

const titles = (page: Page) => page.locator('.index-item .index-title').allTextContents();
const activeNode = (page: Page) => page.evaluate(() => (document.activeElement as HTMLElement | null)?.dataset.node ?? null);
const before = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

test('a dated graph lists dated nodes by start date, then undated nodes alphabetically', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const byTitle = (x: { title: string }, y: { title: string }) =>
    before(x.title.toLowerCase(), y.title.toLowerCase()) || before(x.title, y.title);
  const dated = b.nodes.filter((n) => n.date).sort((x, y) => x.date!.start - y.date!.start || byTitle(x, y));
  const undated = b.nodes.filter((n) => !n.date).sort(byTitle);
  expect(undated.length).toBeGreaterThan(0);
  expect(await titles(page)).toEqual([...dated, ...undated].map((n) => n.title));
  await expect(page.locator('.index-count')).toHaveText(`(${b.nodes.length})`);
  // Each entry shows its date.
  await expect(page.locator('.index-entry', { hasText: 'First event' }).locator('.index-date')).toHaveText('28 Jun 1919');
});

test('a free graph lists nodes alphabetically', async ({ page }) => {
  await openGraph(page, '_feature-test-undated', '', { sidebar: true });
  const b = await bundle(page, '_feature-test-undated');
  const expected = b.nodes
    .map((n) => n.title)
    .sort((x, y) => before(x.toLowerCase(), y.toLowerCase()) || before(x, y));
  expect(await titles(page)).toEqual(expected);
});

test('search filters the list by title, ignoring case', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const search = page.getByRole('searchbox', { name: 'Search the index by title' });
  await search.fill('RANGE');
  const expected = b.nodes.filter((n) => n.title.toLowerCase().includes('range')).length;
  expect(expected).toBeGreaterThan(1);
  await expect(indexEntries(page)).toHaveCount(expected);
  await expect(page.locator('.index-status')).toHaveText(`${expected} of ${b.nodes.length} events`);
  await search.fill('no such event');
  await expect(indexEntries(page)).toHaveCount(0);
  await expect(page.locator('.index-status')).toHaveText('No events match.');
  // Esc clears the search.
  await search.press('Escape');
  await expect(search).toHaveValue('');
  await expect(indexEntries(page)).toHaveCount(b.nodes.length);
});

test('the list is one tab stop, and the arrow keys, Home and End move through it', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  await expect(page.locator('.index-entry[tabindex="0"]')).toHaveCount(1);

  const search = page.getByRole('searchbox');
  await search.focus();
  await page.keyboard.press('ArrowDown');
  expect(await page.evaluate(() => document.activeElement?.classList.contains('index-entry'))).toBe(true);
  const first = await activeNode(page);
  await page.keyboard.press('ArrowDown');
  expect(await activeNode(page)).not.toBe(first);
  await page.keyboard.press('ArrowUp');
  expect(await activeNode(page)).toBe(first);
  await page.keyboard.press('End');
  const last = await activeNode(page);
  expect(last).not.toBe(first);
  await page.keyboard.press('ArrowDown'); // stays on the last one
  expect(await activeNode(page)).toBe(last);
  await page.keyboard.press('Home');
  expect(await activeNode(page)).toBe(first);

  // The entry that had focus is where Tab comes back to.
  await page.keyboard.press('ArrowDown');
  const second = await activeNode(page);
  await search.focus();
  await page.keyboard.press('Tab');
  expect(await activeNode(page)).toBe(second);

  // A keyboard-only reader reaches every node.
  await page.keyboard.press('Home');
  const seen = new Set<string | null>([await activeNode(page)]);
  for (let i = 1; i < b.nodes.length; i++) {
    await page.keyboard.press('ArrowDown');
    seen.add(await activeNode(page));
  }
  expect(seen.size).toBe(b.nodes.length);
});

test('arrow keys skip entries the search hid', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  await page.getByRole('searchbox').fill('cycle');
  await expect(indexEntries(page)).toHaveCount(3);
  await page.getByRole('searchbox').press('ArrowDown');
  const seen: string[] = [];
  for (let i = 0; i < 3; i++) {
    seen.push((await page.evaluate(() => document.activeElement?.textContent)) ?? '');
    await page.keyboard.press('ArrowDown');
  }
  expect(seen.every((t) => t.toLowerCase().includes('cycle'))).toBe(true);
  expect(new Set(seen).size).toBe(3);
});

test('focusing an entry lights its node, and only an off-screen node moves the view', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const entry = (id: string) => page.locator('.index-entry', { has: page.locator(`.index-title`, { hasText: b.nodes.find((n) => n.id === id)!.title }) }).first();
  const viewport = { w: 1280 - 340, h: 800 };
  const fullyVisible = async (id: string) => {
    const n = await node(page, id);
    return n.x >= 0 && n.y >= 0 && n.x + n.w <= viewport.w && n.y + n.h <= viewport.h;
  };

  // An on-screen node is lit, and the camera stays where it is.
  expect(await fullyVisible('first-event')).toBe(true);
  const start = await camera(page);
  await entry('first-event').focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  expect(await activeNode(page)).toBe(String(b.nodes.findIndex((n) => n.id === 'first-event')));
  await expect.poll(async () => (await node(page, 'first-event')).emphasis).toBe('hovered');
  expect(await camera(page)).toEqual(start);

  // An off-screen one is panned into view, without a change of zoom.
  const far = (await nodes(page)).find((n) => n.x + n.w < 0 || n.x > viewport.w)!;
  expect(far).toBeTruthy();
  expect(await fullyVisible(far.id)).toBe(false);
  await page.getByRole('searchbox').focus();
  await entry(far.id).focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  await landed(page);
  await expect.poll(async () => fullyVisible(far.id)).toBe(true);
  expect((await camera(page)).scale).toBe(start.scale);
  expect((await node(page, far.id)).emphasis).toBe('hovered');

  // Leaving the list lets the node go.
  await page.getByRole('searchbox').focus();
  await expect.poll(async () => (await nodes(page)).every((n) => n.emphasis === 'normal')).toBe(true);
});

test('Enter opens the node, and Esc returns focus to the entry', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const index = b.nodes.findIndex((n) => n.id === 'first-event');
  const entry = page.locator(`.index-entry[data-node="${index}"]`);
  await entry.focus();
  await page.keyboard.press('Enter');
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('First event');
  expect(page.url()).toContain('#/_feature-test/first-event');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await activeNode(page)).toBe(String(index));
  await expect(entry).toBeFocused();
});

test('a click on an entry opens it, and closing returns focus to the entry that opened it', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  await page.locator('.index-entry', { hasText: 'Second event' }).click();
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('Second event');
  // Hop to another node from inside, then close: focus goes to the entry of the node the reader ended on.
  await page.locator('.overlay-arrow-column[data-side="causes"] .overlay-arrow').first().click();
  await expect(page.locator('#overlay-title')).toHaveText('First event');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  await expect(page.locator('.index-entry[data-node]', { hasText: 'First event' })).toBeFocused();
});

test('opening from the canvas returns focus to the canvas area, not the index', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const n = await node(page, 'first-event');
  await page.mouse.click((await canvasLeft(page)) + n.x + n.w / 2, n.y + n.h / 2);
  await overlayPhase(page, 'open');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await page.evaluate(() => document.activeElement?.classList.contains('canvas-area'))).toBe(true);
});

test('entries of greyed nodes are dimmed, and still open', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  await page.getByRole('checkbox', { name: 'political' }).uncheck();
  const political = b.nodes.filter((n) => n.category === 'political').length;
  await expect(page.locator('.index-entry.greyed')).toHaveCount(political);
  await page.locator('.index-entry.greyed', { hasText: 'First event' }).click();
  await overlayPhase(page, 'open');
});
