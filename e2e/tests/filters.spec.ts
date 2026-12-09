// Filters grey nodes and edges; they never hide them. Scenarios: docs/features/filters.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import { bundle, canvasLeft, center, edges, node, nodes, openGraph, overlayPhase } from './hooks';

const reset = (page: Page) => page.getByRole('button', { name: 'Reset filters' });
const greyedIds = async (page: Page) => (await nodes(page)).filter((n) => n.greyed).map((n) => n.id).sort();

test('with no filter set, nothing is greyed and there is no reset button', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  expect(await greyedIds(page)).toEqual([]);
  expect((await edges(page)).some((e) => e.greyed)).toBe(false);
  await expect(reset(page)).toBeHidden();
});

test('a category checkbox greys that category, and its edges; the legend switches the same filter', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const political = b.nodes.filter((n) => n.category === 'political').map((n) => n.id).sort();
  expect(political.length).toBeGreaterThan(1);

  await page.getByRole('checkbox', { name: 'political' }).uncheck();
  expect(await greyedIds(page)).toEqual(political);
  // An edge is greyed when either of its ends is, and only then.
  for (const e of await edges(page)) {
    expect(e.greyed, `${e.source} → ${e.target}`).toBe(political.includes(e.source) || political.includes(e.target));
  }
  await expect(reset(page)).toBeVisible();
  const swatch = page.locator('.legend-item', { hasText: 'political' });
  await expect(swatch).toHaveAttribute('aria-pressed', 'false');

  // A click on the legend switches it back on, and the checkbox follows.
  await swatch.click();
  await expect(page.getByRole('checkbox', { name: 'political' })).toBeChecked();
  expect(await greyedIds(page)).toEqual([]);
  await expect(reset(page)).toBeHidden();

  // And the other way round: a legend click greys, and the checkbox follows.
  await page.locator('.legend-item', { hasText: 'economic' }).click();
  await expect(page.getByRole('checkbox', { name: 'economic' })).not.toBeChecked();
  expect(await greyedIds(page)).toEqual(b.nodes.filter((n) => n.category === 'economic').map((n) => n.id).sort());
});

test('uncategorized nodes follow their own checkbox', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const none = b.nodes.filter((n) => n.category === null).map((n) => n.id).sort();
  expect(none.length).toBeGreaterThan(0);
  await page.getByRole('checkbox', { name: 'Uncategorized' }).uncheck();
  expect(await greyedIds(page)).toEqual(none);
});

test('the kind toggles grey major or minor nodes', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const ids = (kind: string) => b.nodes.filter((n) => n.kind === kind).map((n) => n.id).sort();
  await page.getByRole('checkbox', { name: 'Minor' }).uncheck();
  expect(await greyedIds(page)).toEqual(ids('minor'));
  await page.getByRole('checkbox', { name: 'Major' }).uncheck();
  expect((await greyedIds(page)).length).toBe(b.nodes.length);
  await page.getByRole('checkbox', { name: 'Minor' }).check();
  expect(await greyedIds(page)).toEqual(ids('major'));
});

test('the date range greys nodes with no part inside it; undated nodes always match', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const dated = b.nodes.filter((n) => n.date);
  const undated = b.nodes.filter((n) => !n.date);
  expect(undated.length).toBeGreaterThan(0);
  const days = (y: number, m: number, d: number) => Math.round(Date.UTC(y, m - 1, d) / 86_400_000);

  // The handles start at the ends of the timeline.
  const lo = page.getByLabel('Earliest date');
  const hi = page.getByLabel('Latest date');
  expect(+(await lo.inputValue())).toBe(Math.min(...dated.map((n) => n.date!.start)));
  expect(+(await hi.inputValue())).toBe(Math.max(...dated.map((n) => n.date!.end)));

  // 1905–1925: the overlap rule, including ranges that start before or end after it.
  const [from, to] = [days(1905, 1, 1), days(1925, 12, 31)];
  await lo.fill(String(from));
  await hi.fill(String(to));
  const outside = dated.filter((n) => !(n.date!.start <= to && n.date!.end >= from)).map((n) => n.id).sort();
  expect(outside.length).toBeGreaterThan(0);
  expect(outside.length).toBeLessThan(dated.length);
  expect(await greyedIds(page)).toEqual(outside);
  for (const n of undated) expect((await node(page, n.id)).greyed, n.id).toBe(false);
  await expect(page.locator('.filter-range-label')).toHaveText('Jan 1905 – Dec 1925');
  await expect(reset(page)).toBeVisible();

  // The handles can't cross.
  await lo.fill(String(days(1930, 1, 1)));
  expect(+(await lo.inputValue())).toBe(to);
});

test('weak arrows are greyed below the minimum strength', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const b = await bundle(page, '_feature-test');
  const strength = (source: string, target: string) => b.edges.find((e) => e.source === source && e.target === target)!.strength;
  const rank = { weak: 0, moderate: 1, strong: 2 };

  await page.getByRole('radio', { name: 'Strong only' }).check();
  for (const e of await edges(page)) expect(e.greyed, `${e.source} → ${e.target}`).toBe(strength(e.source, e.target) !== 'strong');
  expect(await greyedIds(page)).toEqual([]); // nodes are untouched

  await page.getByRole('radio', { name: 'Moderate and stronger' }).check();
  for (const e of await edges(page)) expect(e.greyed).toBe(rank[strength(e.source, e.target)] < 1);
  await page.getByRole('radio', { name: 'Show every arrow' }).check();
  await expect(reset(page)).toBeHidden();
});

test('Reset filters restores every criterion at once', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  await page.getByRole('checkbox', { name: 'political' }).uncheck();
  await page.getByRole('checkbox', { name: 'Minor' }).uncheck();
  await page.getByRole('radio', { name: 'Strong only' }).check();
  await page.getByLabel('Earliest date').fill('-10000');
  expect((await greyedIds(page)).length).toBeGreaterThan(3);

  await reset(page).click();
  expect(await greyedIds(page)).toEqual([]);
  expect((await edges(page)).some((e) => e.greyed)).toBe(false);
  await expect(page.getByRole('checkbox', { name: 'political' })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Minor' })).toBeChecked();
  await expect(page.getByRole('radio', { name: 'Show every arrow' })).toBeChecked();
  await expect(reset(page)).toBeHidden();
  const b = await bundle(page, '_feature-test');
  expect(+(await page.getByLabel('Earliest date').inputValue())).toBe(Math.min(...b.nodes.filter((n) => n.date).map((n) => n.date!.start)));
});

test('greyed nodes stay clickable', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  await page.getByRole('checkbox', { name: 'political' }).uncheck();
  const n = await node(page, 'first-event'); // political
  expect(n.greyed).toBe(true);
  const left = await canvasLeft(page);
  await page.mouse.click(left + center(n).x, center(n).y);
  await overlayPhase(page, 'open');
  await expect(page.locator('#overlay-title')).toHaveText('First event');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  // Closing leaves the filter as it was.
  expect((await node(page, 'first-event')).greyed).toBe(true);
});

test('a graph without dates has category, kind and strength filters, and no date range', async ({ page }) => {
  await openGraph(page, '_feature-test-undated', '', { sidebar: true });
  await expect(page.getByLabel('Earliest date')).toHaveCount(0);
  const b = await bundle(page, '_feature-test-undated');
  const cat = Object.keys(b.overview.categories)[0];
  await page.getByRole('checkbox', { name: cat, exact: true }).uncheck();
  expect(await greyedIds(page)).toEqual(b.nodes.filter((n) => n.category === cat).map((n) => n.id).sort());
});
