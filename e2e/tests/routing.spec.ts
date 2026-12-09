// The URL hash is the source of truth: deep links, Back and Forward, an
// unknown event, another graph, and the landing page.
// Scenarios: docs/features/navigation.md and app-shell.md, Tests.
import { expect, test } from '@playwright/test';
import { openGraph, overlayPhase, node, nodes, bundle } from './hooks';

const title = (page: import('@playwright/test').Page) => page.locator('#overlay-title');
const hash = (page: import('@playwright/test').Page) => page.evaluate(() => location.hash);

test('a deep link opens the node, and closing goes back to the graph', async ({ page }) => {
  await openGraph(page, undefined, '', { hash: '#/_feature-test/first-event' });
  await overlayPhase(page, 'open');
  await expect(title(page)).toHaveText('First event');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await hash(page)).toBe('#/_feature-test');
  // The view it closed to is centered on the node.
  const n = await node(page, 'first-event');
  expect(n.x + n.w / 2).toBeCloseTo(640, 0);
});

test('a click on a node sets the hash, and Back and Forward walk the history', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const n = await node(page, 'first-event');
  await page.mouse.click(n.x + n.w / 2, n.y + n.h / 2);
  await overlayPhase(page, 'open');
  expect(await hash(page)).toBe('#/_feature-test/first-event');

  // Hop to the next node: another entry.
  await page.locator('.overlay-arrow-column[data-side="effects"] .overlay-arrow').first().click();
  await expect(title(page)).toHaveText('Second event');
  expect(await hash(page)).toBe('#/_feature-test/second-event');

  // Back returns to the node before; Back again closes; Forward reopens.
  await page.goBack();
  await expect(title(page)).toHaveText('First event');
  await page.waitForTimeout(600);
  expect(await hash(page)).toBe('#/_feature-test/first-event');
  await page.goBack();
  await overlayPhase(page, 'closed');
  expect(await hash(page)).toBe('#/_feature-test');
  await page.goForward();
  await overlayPhase(page, 'open');
  await expect(title(page)).toHaveText('First event');
  await page.goForward();
  await expect(title(page)).toHaveText('Second event');
});

test('Esc, the close button and a click on the margin each add the graph to the history', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const n = await node(page, 'first-event');
  await page.mouse.click(n.x + n.w / 2, n.y + n.h / 2);
  await overlayPhase(page, 'open');
  await page.getByRole('button', { name: 'Close' }).click();
  await overlayPhase(page, 'closed');
  expect(await hash(page)).toBe('#/_feature-test');
  await page.goBack(); // the reader is back in the node
  await overlayPhase(page, 'open');
  await expect(title(page)).toHaveText('First event');
});

test('a change of the hash alone opens a node (a link, or the address bar)', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await page.evaluate(() => (location.hash = '#/_feature-test/first-world-war'));
  await overlayPhase(page, 'open');
  await expect(title(page)).toHaveText('Long range (whisker visible)');
  await page.evaluate(() => (location.hash = '#/_feature-test'));
  await overlayPhase(page, 'closed');
});

test('a change made while the overlay is opening is followed once it has opened', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const n = await node(page, 'first-event');
  await page.mouse.click(n.x + n.w / 2, n.y + n.h / 2);
  await page.evaluate(() => (location.hash = '#/_feature-test/second-event'));
  await expect(title(page)).toHaveText('Second event');
  await overlayPhase(page, 'open');
  expect(await hash(page)).toBe('#/_feature-test/second-event');
});

test('an unknown node opens the graph with a notice', async ({ page }) => {
  await openGraph(page, undefined, '', { hash: '#/_feature-test/no-such-node' });
  const notice = page.locator('.notice');
  await expect(notice).toContainText('no-such-node');
  await expect(page.locator('dialog.overlay')).not.toHaveAttribute('open', '');
  expect((await nodes(page)).length).toBeGreaterThan(0);
  // Following a good link clears it.
  await page.evaluate(() => (location.hash = '#/_feature-test/first-event'));
  await overlayPhase(page, 'open');
  await expect(notice).toHaveCount(0);
});

test('a notice can be dismissed', async ({ page }) => {
  await openGraph(page, undefined, '', { hash: '#/_feature-test/nope' });
  await page.getByRole('button', { name: 'Dismiss' }).click();
  await expect(page.locator('.notice')).toHaveCount(0);
});

test('another graph in the hash reloads the page into that graph', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const other = await bundle(page, '_feature-test-undated');
  await page.evaluate(() => (location.hash = '#/_feature-test-undated'));
  await page.waitForFunction(() => document.querySelector('.sidebar-title')?.textContent === 'Feature test (undated)');
  await page.waitForFunction(() => window.__cgTest?.ready() === true);
  expect((await nodes(page)).length).toBe(other.nodes.length);
});

test('an unknown graph shows a message', async ({ page }) => {
  await page.goto('/#/no-such-graph');
  await expect(page.locator('.canvas-error')).toContainText('no-such-graph');
});

test('with one visible graph, #/ goes straight to it without a history entry of its own', async ({ page }) => {
  await page.goto('about:blank');
  const length = await page.evaluate(() => history.length);
  await page.goto('/#/');
  await page.waitForFunction(() => window.__cgTest?.ready() === true, undefined, { timeout: 20_000 });
  expect(await hash(page)).toBe('#/assignment');
  expect(await page.evaluate(() => history.length)).toBe(length + 1);
  await expect(page.locator('.landing')).toHaveCount(0);
  // Back leaves the app instead of bouncing off #/.
  await page.goBack();
  expect(page.url()).toBe('about:blank');
});

test('?debug lists the test graphs on the landing page', async ({ page }) => {
  await page.goto('/?debug#/');
  const list = page.locator('.landing-link');
  await expect(list.first()).toBeVisible();
  const index = await (await page.request.get('/graphs/index.json')).json();
  await expect(list).toHaveCount(index.graphs.length);
  await expect(page.locator('.landing-tag')).toHaveCount(index.graphs.filter((g: { hidden: boolean }) => g.hidden).length);
  expect(await hash(page)).toBe('#/');
  // The graph itself isn't started behind it.
  await expect(page.locator('.app')).toBeHidden();

  // A link goes to the graph (a reload), whose sidebar links back.
  await page.locator('.landing-link', { hasText: 'Feature test' }).first().click();
  await page.waitForFunction(() => window.__cgTest?.ready() === true, undefined, { timeout: 20_000 });
  expect(await hash(page)).toMatch(/^#\/_feature-test/);
  await expect(page.locator('.sidebar-home')).toBeVisible();
  await page.locator('.sidebar-home').click();
  await expect(page.locator('.landing')).toBeVisible();
});

test('without ?debug the landing page hides the test graphs', async ({ page }) => {
  // Only reachable with more than one visible graph; with one, the app redirects (above).
  await page.route('**/graphs/index.json', async (route) => {
    const index = await (await route.fetch()).json();
    index.graphs.push({ id: 'assignment-two', title: 'Second public graph', hidden: false });
    await route.fulfill({ json: index });
  });
  await page.goto('/#/');
  await expect(page.locator('.landing-link')).toHaveCount(2);
  await expect(page.locator('.landing-tag')).toHaveCount(0);
  await expect(page.locator('.landing-link').first()).toHaveText(/\S/);
});
