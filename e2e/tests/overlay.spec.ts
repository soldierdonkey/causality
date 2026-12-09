// The node overlay: opens by clicking a node, shows the node's Markdown, and
// closes again. Scenarios: docs/features/viewer.md, Tests.
import { expect, test, type Page } from '@playwright/test';
import { camera, center, node, nodes, onScreen, openGraph, openNode, overlayDialog, overlayPhase, panel } from './hooks';

const VIEWPORT = { width: 1280, height: 800 };
/** The panel's resting rectangle in a dated graph: 96 px at the sides, 32 px
 * below the 28 px time ruler, 32 px above the bottom. */
const FULL = { x: 96, y: 28 + 32, width: 1280 - 192, height: 800 - 28 - 32 - 32 };

const box = async (page: Page) => (await panel(page).boundingBox())!;

test('a click opens the node: the camera centers it, the panel shows its Markdown', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  await expect(overlayDialog(page)).not.toHaveAttribute('open', '');
  await openNode(page, 'first-event');

  // The camera dove to the node, at least DIVE_SCALE, never zooming out.
  const after = await camera(page);
  expect(after.scale).toBeCloseTo(Math.max(before.scale, 2), 3);
  const n = await node(page, 'first-event');
  expect(center(n).x).toBeCloseTo(VIEWPORT.width / 2, 0);
  expect(center(n).y).toBeCloseTo(VIEWPORT.height / 2, 0);

  const dialog = overlayDialog(page);
  await expect(dialog).toHaveAttribute('open', '');
  await expect(dialog).toHaveAttribute('aria-labelledby', 'overlay-title');
  await expect(page.locator('#overlay-title')).toHaveText('First event');
  await expect(page.locator('.overlay-date')).toHaveText('28 Jun 1919');
  await expect(page.locator('.overlay-chip')).toHaveText('political');
  await expect(page.locator('.overlay-tag')).toHaveCount(0); // a major node
  await expect(page.locator('.overlay-body')).toContainText('The root node.');
  expect(await box(page)).toEqual(FULL);

  // Focus is on the panel, and Tab never leaves the dialog.
  expect(await page.evaluate(() => document.activeElement?.classList.contains('overlay-panel'))).toBe(true);
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press('Tab');
    expect(await page.evaluate(() => !!document.activeElement?.closest('dialog.overlay'))).toBe(true);
  }
});

test('sources, both lists and images', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');

  const sources = page.locator('.overlay-sources li');
  await expect(sources).toHaveCount(2);
  await expect(sources.first()).toHaveText('A placeholder source, 2026.');
  const link = sources.nth(1).locator('a');
  await expect(link).toHaveText('A source with a link');
  await expect(link).toHaveAttribute('href', 'https://example.org/source');
  await expect(link).toHaveAttribute('target', '_blank');
  await expect(link).toHaveAttribute('rel', 'noopener');

  // Earliest first; the headings and edge labels are shown.
  const headings = page.locator('.overlay-connections h2');
  await expect(headings).toHaveText(['← Caused by', 'Led to →']);
  await expect(page.locator('.overlay-connections').first().locator('li')).toHaveText([
    'Long range (whisker visible) – Defeat and the peace conference',
  ]);
  await expect(page.locator('.overlay-connections').nth(1).locator('li')).toHaveText([
    'Second event – Leads to the second event',
  ]);

  // The image (written as ../images/… in the node's file) loads.
  const images = page.locator('.overlay-body img');
  await expect(images).toHaveCount(1);
  for (const img of await images.all()) {
    await expect.poll(() => img.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth)).toBeGreaterThan(0);
  }
});

test('Markdown: web links open in a new tab, other links and raw HTML are plain text', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const body = page.locator('.overlay-body');
  const web = body.locator('a[href="https://example.org/page"]');
  await expect(web).toHaveText('web link');
  await expect(web).toHaveAttribute('target', '_blank');
  await expect(web).toHaveAttribute('rel', 'noopener');
  await expect(body.locator('a[href="mailto:test@example.org"]')).toHaveAttribute('target', '_blank');
  // The other two links, the raw <b>, and the wiki links are text.
  await expect(body.locator('a:not(.wiki-link)')).toHaveCount(2);
  await expect(body.locator('b')).toHaveCount(0);
  await expect(body.locator('h3')).toHaveText('Markdown in the viewer');
  const text = await body.innerText();
  expect(text).toContain('This link and this one are shown as plain text, and so is <b>raw HTML</b>.');
  expect(text).toContain('A bare Second event shows the title of its node, and [[code]] stays as written.');
  expect(text).toContain('It leads to Second event, and follows the long range.');
});

test('Esc, ✕ and a click on the margin close it, back to the same view', async ({ page }) => {
  test.setTimeout(90_000); // six rounds of opening and closing, in software rendering
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  const closers: [string, () => Promise<void>][] = [
    ['Esc', () => page.keyboard.press('Escape')],
    ['the ✕', () => page.getByRole('button', { name: 'Close' }).click()],
    // Away from the arrow buttons, which sit at the middle of each margin.
    ['the left margin', () => page.mouse.click(40, 120)],
    ['the right margin', () => page.mouse.click(1240, 120)],
    ['above the panel', () => page.mouse.click(640, 12)],
    ['below the panel', () => page.mouse.click(640, 790)],
  ];
  for (const [name, close] of closers) {
    await openNode(page, 'first-event');
    await close();
    await overlayPhase(page, 'closed');
    await expect(overlayDialog(page), name).not.toHaveAttribute('open', '');
    expect(await camera(page), name).toEqual(before);
  }
});

test('a click inside the panel does not close it', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  await page.locator('#overlay-title').click();
  await page.locator('.overlay-body').click();
  await page.waitForTimeout(300);
  await overlayPhase(page, 'open');
});

test('a node without a body gets a short panel, centered', async ({ page }) => {
  await openGraph(page, '_feature-test');
  // Major (`mutual-b`) and minor (`second-event`) alike.
  for (const [id, minor] of [['mutual-b', false], ['second-event', true]] as const) {
    const n = (await nodes(page)).find((x) => x.id === id)!;
    expect(onScreen([n]).length, `${id} is on screen`).toBe(1);
    await openNode(page, id);
    const b = await box(page);
    expect(b.x).toBe(FULL.x);
    expect(b.width).toBe(FULL.width);
    expect(b.height).toBeLessThan(FULL.height / 2);
    expect(b.y + b.height / 2).toBeCloseTo(FULL.y + FULL.height / 2, 0);
    await expect(panel(page)).toHaveClass(/short/);
    await expect(page.locator('.overlay-body')).toHaveCount(0);
    await expect(page.locator('.overlay-tag')).toHaveCount(minor ? 1 : 0);
    await expect(page.locator('.overlay-date')).not.toBeEmpty();
    await expect(page.locator('.overlay-connections')).not.toHaveCount(0);
    // The empty space around it closes, like any margin.
    await page.mouse.click(640, 60);
    await overlayPhase(page, 'closed');
  }
});

test('the canvas takes no input while the overlay is open', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await openNode(page, 'first-event');
  const open = await camera(page);
  // A wheel and a drag over the panel's margins and over the panel.
  await page.mouse.move(40, 400);
  await page.mouse.wheel(0, -400);
  await page.mouse.move(640, 400);
  await page.mouse.wheel(0, 400);
  expect(await camera(page)).toEqual(open);
  expect(await page.evaluate(() => window.__cgTest!.hovered())).toBeNull();
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
});

test('closing halfway through opening returns to the same view', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  const at = center(await node(page, 'first-event'));
  await page.mouse.click(at.x, at.y);
  // The click set the address; the overlay opens when the router hears it.
  await expect(overlayDialog(page)).toHaveAttribute('open', '');
  await page.keyboard.press('Escape'); // the transition has barely started
  await overlayPhase(page, 'closed');
  expect(await camera(page)).toEqual(before);
});

test('the transition: the camera dives, the panel grows, and both end where they should', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const frames = await page.evaluate(
    () =>
      new Promise<{ scale: number; width: number; opacity: number; backdrop: number }[]>((resolve) => {
        const samples: { scale: number; width: number; opacity: number; backdrop: number }[] = [];
        const dialog = document.querySelector('dialog.overlay')!;
        const sample = () => {
          const panel = document.querySelector('.overlay-panel') as HTMLElement;
          samples.push({
            scale: window.__cgTest!.camera().scale,
            width: panel.getBoundingClientRect().width,
            opacity: Number(getComputedStyle(panel).opacity),
            backdrop: Number(getComputedStyle(document.querySelector('.overlay-backdrop')!).opacity),
          });
          if (dialog.getAttribute('data-phase') !== 'open') requestAnimationFrame(() => setTimeout(sample, 0));
          else resolve(samples);
        };
        const n = window.__cgTest!.nodes().find((x) => x.id === 'first-event')!;
        const target = document.querySelector('canvas')!;
        const opts = { clientX: n.x + n.w / 2, clientY: n.y + n.h / 2, pointerId: 1, button: 0, bubbles: true };
        target.dispatchEvent(new PointerEvent('pointerdown', opts));
        target.dispatchEvent(new PointerEvent('pointerup', opts));
        requestAnimationFrame(() => setTimeout(sample, 0));
      }),
  );
  expect(frames.length).toBeGreaterThan(3);
  for (let i = 1; i < frames.length; i++) {
    expect(frames[i].scale, `scale at ${i}`).toBeGreaterThanOrEqual(frames[i - 1].scale - 1e-4);
    expect(frames[i].width, `width at ${i}`).toBeGreaterThanOrEqual(frames[i - 1].width - 1);
    expect(frames[i].backdrop, `backdrop at ${i}`).toBeGreaterThanOrEqual(frames[i - 1].backdrop - 1e-4);
  }
  expect(frames[0].backdrop).toBeLessThan(0.5);
  const last = frames[frames.length - 1];
  expect(last).toMatchObject({ opacity: 1, backdrop: 1, width: FULL.width });
});

test('reduced motion: the camera stays and the overlay fades in', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openGraph(page, '_feature-test');
  const before = await camera(page);
  await openNode(page, 'first-event');
  expect(await camera(page)).toEqual(before);
  expect(await box(page)).toEqual(FULL);
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await camera(page)).toEqual(before);
});

test('focus returns to the canvas area, wherever it was before opening', async ({ page }) => {
  await openGraph(page, '_feature-test');
  await page.evaluate(() => {
    const probe = document.createElement('button');
    probe.id = 'probe';
    probe.textContent = 'probe';
    document.body.append(probe);
  });
  // Press a node, focus the probe while the button is down, and release.
  const at = center(await node(page, 'first-event'));
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.evaluate(() => document.getElementById('probe')!.focus());
  await page.mouse.up();
  await overlayPhase(page, 'open');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  const onCanvasArea = () => page.evaluate(() => document.activeElement?.classList.contains('canvas-area'));
  expect(await onCanvasArea()).toBe(true);

  // With nothing focused before, it is the same.
  await page.evaluate(() => (document.activeElement as HTMLElement).blur());
  await openNode(page, 'first-event');
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await onCanvasArea()).toBe(true);
});

test('a graph with renamed relation headings shows them', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  await openNode(page, 'middle');
  await expect(page.locator('.overlay-connections h2')).toHaveText(['← Preceded by', 'Followed by →']);
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
});

test('the 200-node stress graph opens and closes a node too', async ({ page }) => {
  test.setTimeout(90_000);
  await openGraph(page, '_stress');
  const before = await camera(page);
  const major = onScreen(await nodes(page)).find((n) => n.kind === 'major' && !n.pill)!;
  await openNode(page, major.id);
  await expect(page.locator('#overlay-title')).toHaveText(major.title);
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await camera(page)).toEqual(before);
});

test('a dated graph keeps the time ruler above the panel, rescaled by the dive', async ({ page }) => {
  await openGraph(page, '_feature-test');
  const labels = () => page.locator('.ruler .tick').allInnerTexts();
  const before = await labels();
  expect(before.length).toBeGreaterThan(0);
  await openNode(page, 'first-event');
  // The marks follow the zoomed camera, and the map no longer shows through the strip.
  await expect.poll(labels).not.toEqual(before);
  expect(await page.locator('.ruler').evaluate((r) => getComputedStyle(r).backgroundColor)).toBe('rgb(247, 245, 240)');
  const ruler = (await page.locator('.ruler').boundingBox())!;
  expect(ruler.y).toBe(0);
  expect((await box(page)).y).toBe(28 + 32); // the ruler's height, then the margin
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
  expect(await page.locator('.ruler').evaluate((r) => getComputedStyle(r).backgroundColor)).toBe('rgba(247, 245, 240, 0.9)');
});

test('a graph without dates has no ruler, so the panel starts 32 px from the top', async ({ page }) => {
  await openGraph(page, '_feature-test-undated');
  await openNode(page, 'middle');
  expect((await box(page)).y).toBe(32);
  await page.keyboard.press('Escape');
  await overlayPhase(page, 'closed');
});
