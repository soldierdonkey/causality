// Accessibility: a keyboard-only walkthrough, text contrast, and reduced
// motion for the animations the other specs don't cover. Scenarios:
// docs/features/accessibility.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import { camera, dragNode, flying, node, nodes, openGraph, overlapping, overlayPhase, settled } from './hooks';

/** A short description of the focused element: its tag, role or class, and name. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const el = document.activeElement as HTMLElement | null;
    if (!el || el === document.body) return 'body';
    const labels = (el as HTMLInputElement).labels;
    const label =
      el.getAttribute('aria-label') ?? labels?.[0]?.textContent?.trim() ?? el.textContent?.trim().slice(0, 40) ?? '';
    return `${el.tagName.toLowerCase()}.${el.className}|${label}`;
  });

/** Presses Tab until `match` is true of the focused element, at most `limit` times. */
async function tabTo(page: Page, match: (described: string) => boolean, limit = 80): Promise<string> {
  for (let i = 0; i < limit; i++) {
    await page.keyboard.press('Tab');
    const now = await focused(page);
    if (match(now)) return now;
  }
  throw new Error(`Tab never reached the element (last: ${await focused(page)})`);
}

test('keyboard only: filter, search, open a node, hop along its connections, close', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });

  // Tab reaches the sidebar's controls in a sensible order, with no trap.
  const seen: string[] = [];
  for (let i = 0; i < 60; i++) {
    await page.keyboard.press('Tab');
    const now = await focused(page);
    if (seen.length && now === seen[0]) break; // Tab has come all the way round
    seen.push(now);
  }
  const joined = seen.join('\n');
  expect(joined).toMatch(/Collapse|‹/); // the sidebar's collapse button
  expect(joined).toContain('political'); // a legend button
  expect(seen.filter((s) => s.includes('index-entry'))).toHaveLength(1); // the list is one tab stop

  // A legend button toggles with Space, and Enter works too.
  await page.getByRole('button', { name: /political/ }).first().focus();
  await page.keyboard.press('Space');
  await expect(page.getByRole('button', { name: /political/ }).first()).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: /political/ }).first()).toHaveAttribute('aria-pressed', 'true');

  // Search, move into the list and open a node with Enter.
  const search = page.getByRole('searchbox');
  await search.focus();
  await page.keyboard.type('second event');
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('.index-entry').filter({ hasText: 'Second event' }).first()).toBeFocused();
  await page.keyboard.press('Enter');
  await overlayPhase(page, 'open');
  expect(page.url()).toContain('#/_feature-test/second-event');
  await expect(page.locator('#overlay-title')).toHaveText('Second event');

  // Focus is inside the overlay; Tab reaches a connection button, Enter hops to it.
  expect(await page.evaluate(() => !!document.activeElement?.closest('dialog.overlay'))).toBe(true);
  await tabTo(page, (d) => d.includes('overlay-arrow'));
  await page.keyboard.press('Enter');
  await expect(page.locator('#overlay-title')).not.toHaveText('Second event');
  const hopped = await page.locator('#overlay-title').textContent();
  await expect(page.locator('dialog.overlay')).toHaveAttribute('data-phase', 'open');
  await page.waitForTimeout(800); // the hop's camera flight

  // Esc closes. The entry of the node the reader ended on is hidden by the search, so focus
  // falls back to the entry they came from: still in the list, never lost to the page.
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(hopped!.trim()).toBe('First event');
  await expect(page.locator('.index-entry', { hasText: 'Second event' }).first()).toBeFocused();
  expect(page.url()).toMatch(/#\/_feature-test$/);
});

test('every node can be opened from the keyboard in the index', async ({ page }) => {
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const count = await page.locator('.index-entry').count();
  expect(count).toBeGreaterThan(20);
  const first = page.locator('.index-entry').first();
  await first.focus();
  await page.keyboard.press('Enter');
  await overlayPhase(page, 'open');
  expect(await page.locator('#overlay-title').textContent()).toBeTruthy();
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
});

/** The WCAG contrast of every piece of text in `selector` against what is behind it. */
function textContrasts(page: Page, selector: string) {
  return page.evaluate((root) => {
    type Rgba = [number, number, number, number];
    const parse = (s: string): Rgba => {
      const m = s.match(/rgba?\(([^)]+)\)/)!;
      const [r, g, b, a = 1] = m[1].split(/[ ,/]+/).filter(Boolean).map(Number);
      return [r, g, b, a];
    };
    const over = (top: Rgba, under: Rgba): Rgba => {
      const a = top[3] + under[3] * (1 - top[3]);
      const mix = (i: number) => (top[i] * top[3] + under[i] * under[3] * (1 - top[3])) / (a || 1);
      return [mix(0), mix(1), mix(2), a];
    };
    const lin = (v: number) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    const lum = (c: Rgba) => 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
    const ratio = (a: Rgba, b: Rgba) => {
      const [x, y] = [lum(a), lum(b)];
      return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
    };
    const background = (el: Element): Rgba => {
      const layers: Rgba[] = [];
      for (let e: Element | null = el; e; e = e.parentElement) layers.push(parse(getComputedStyle(e).backgroundColor));
      let out: Rgba = [247, 245, 240, 1]; // the page
      for (const l of layers.reverse()) out = over(l, out);
      return out;
    };
    const results: { text: string; ratio: number; color: string }[] = [];
    for (const el of document.querySelectorAll(`${root} *`)) {
      const own = [...el.childNodes].filter((n) => n.nodeType === 3 && n.textContent!.trim());
      if (!own.length) continue;
      const style = getComputedStyle(el);
      if (style.visibility === 'hidden' || style.display === 'none' || +style.opacity < 1) continue;
      // Controls the reader has turned off, and greyed index entries, are inactive components.
      if (el.closest('[disabled], [aria-disabled="true"]')) continue;
      const bg = background(el);
      const fg = over(parse(style.color), bg);
      results.push({ text: own[0].textContent!.trim().slice(0, 30), ratio: ratio(fg, bg), color: style.color });
    }
    return results;
  }, selector);
}

for (const graph of ['_feature-test', 'assignment']) {
  test(`${graph}: sidebar text has 4.5:1 contrast`, async ({ page }) => {
    await openGraph(page, graph, '', { sidebar: true });
    // Turn one category off, so the struck-through legend item and the dimmed index entries count too.
    await page.locator('.legend-item').first().click();
    await expect(page.locator('.legend-item.off')).toHaveCount(1);
    await expect(page.locator('.index-entry.greyed').first()).toBeVisible();
    const results = await textContrasts(page, 'aside.sidebar');
    expect(results.length).toBeGreaterThan(10);
    expect(results.filter((r) => r.ratio < 4.5), 'text under 4.5:1').toEqual([]);
  });

  test(`${graph}: the overlay's text has 4.5:1 contrast`, async ({ page }) => {
    await openGraph(page, graph, '', { sidebar: true });
    await page.locator('.index-entry').nth(2).focus();
    await page.keyboard.press('Enter');
    await overlayPhase(page, 'open');
    const results = await textContrasts(page, 'dialog.overlay');
    expect(results.length).toBeGreaterThan(3);
    expect(results.filter((r) => r.ratio < 4.5), 'text under 4.5:1').toEqual([]);
  });
}

test('reduced motion: a node dropped on the grid is in place at once, with no glide', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openGraph(page, '_feature-test-undated');
  const before = await node(page, 'start-here');
  // dragNode waits for rest; here the layout must already be asleep when the button comes up.
  const from = { x: before.x + before.w / 2, y: before.y + before.h / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x - 150, from.y - 150, { steps: 20 });
  await page.mouse.up();
  expect(await page.evaluate(() => window.__cgTest!.asleep())).toBe(true);
  const after = await node(page, 'start-here');
  expect(after.wx % 40).toBeCloseTo(0, 3);
  expect(after.wy % 28).toBeCloseTo(0, 3);
  expect(overlapping(await nodes(page))).toEqual([]);
});

test('reduced motion: Reset layout puts the nodes back at once', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openGraph(page, '_feature-test-undated');
  const before = await node(page, 'start-here');
  await dragNode(page, 'start-here', -150, -150);
  expect((await node(page, 'start-here')).wx).not.toBe(before.wx);
  await page.getByRole('button', { name: /reset layout/i }).click();
  expect(await page.evaluate(() => window.__cgTest!.asleep())).toBe(true);
  const after = await node(page, 'start-here');
  expect([after.wx, after.wy]).toEqual([before.wx, before.wy]);
});

test('reduced motion: focusing an off-screen index entry brings it in with a jump', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openGraph(page, '_feature-test', '', { sidebar: true });
  const all = await nodes(page);
  const far = all.find((n) => n.x + n.w < 0 || n.x > 1280 || n.y + n.h < 0 || n.y > 800);
  expect(far, 'a node outside the view').toBeTruthy();
  const before = await camera(page);
  await page.locator('.index-entry', { hasText: far!.title }).first().focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  expect(await flying(page)).toBe(false);
  expect(await camera(page)).not.toEqual(before);
  await settled(page);
});
