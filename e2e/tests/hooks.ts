// Typed access to `window.__cgTest` (crates/app/src/test_hooks.rs).
import { expect, type Page } from '@playwright/test';

export type Emphasis = 'normal' | 'hovered' | 'lit' | 'dimmed';
export interface NodeInfo {
  id: string;
  title: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** The center of the box in world units. */
  wx: number;
  wy: number;
  kind: 'major' | 'minor';
  emphasis: Emphasis;
  greyed: boolean;
  pill: boolean;
  truncated: boolean;
}
export interface EdgeInfo {
  source: string;
  target: string;
  x: number | null;
  y: number | null;
  emphasis: Emphasis;
  /** Greyed by a filter, or because one of its ends is. */
  greyed: boolean;
}
export interface CameraInfo {
  x: number;
  y: number;
  scale: number;
}

type Hooks = {
  ready(): boolean;
  frames(): number;
  nodes(): NodeInfo[];
  edges(): EdgeInfo[];
  camera(): CameraInfo;
  hovered(): { node: number } | { edge: number } | null;
  asleep(): boolean;
  flying(): boolean;
  pinned(): { source: string; target: string } | null;
};

declare global {
  interface Window {
    __cgTest?: Hooks;
  }
}

/** Opens a graph in a fresh page load and waits for its first frame. The
 * sidebar is collapsed unless `sidebar` is true, so that the canvas fills the
 * window, as most scenarios assume; the reader's choice is remembered in
 * localStorage (`cg.sidebar.open`), so this sets it first. */
export async function openGraph(
  page: Page,
  graph?: string,
  query = '',
  options: { sidebar?: boolean; hash?: string } = {},
): Promise<void> {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto('about:blank');
  await page.goto('/graphs/index.json'); // the app's origin, so its localStorage
  await page.evaluate((open) => localStorage.setItem('cg.sidebar.open', String(open)), options.sidebar ?? false);
  await page.goto(`/${query}${options.hash ?? (graph ? `#/${graph}` : '')}`);
  await page.waitForFunction(() => window.__cgTest?.ready() === true, undefined, { timeout: 20_000 });
  expect(errors).toEqual([]);
}

export const nodes = (page: Page) => page.evaluate(() => window.__cgTest!.nodes());
export const edges = (page: Page) => page.evaluate(() => window.__cgTest!.edges());
export const camera = (page: Page) => page.evaluate(() => window.__cgTest!.camera());
export const frames = (page: Page) => page.evaluate(() => window.__cgTest!.frames());
export const asleep = (page: Page) => page.evaluate(() => window.__cgTest!.asleep());
export const flying = (page: Page) => page.evaluate(() => window.__cgTest!.flying());
export const pinned = (page: Page) => page.evaluate(() => window.__cgTest!.pinned());

/** Waits until the camera has finished flying to a new view. */
export async function landed(page: Page): Promise<void> {
  await expect.poll(() => flying(page), { timeout: 10_000 }).toBe(false);
}

/** Waits until the layout has come to rest. */
export async function settled(page: Page): Promise<void> {
  await expect.poll(() => asleep(page), { timeout: 15_000 }).toBe(true);
}

export const node = async (page: Page, id: string) => (await nodes(page)).find((n) => n.id === id)!;

/** Whether two nodes' footprints (160×56 world units) overlap. */
export function overlap(a: NodeInfo, b: NodeInfo): boolean {
  return Math.abs(a.wx - b.wx) < 159.9 && Math.abs(a.wy - b.wy) < 55.9;
}

/** Every pair of overlapping nodes, as "a+b". */
export function overlapping(all: NodeInfo[]): string[] {
  return all.flatMap((a, i) => all.slice(i + 1).filter((b) => overlap(a, b)).map((b) => `${a.id}+${b.id}`));
}

/** Drags a node by (dx, dy) CSS pixels and waits for the layout to rest. */
export async function dragNode(page: Page, id: string, dx: number, dy: number): Promise<void> {
  const from = center(await node(page, id));
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + dx, from.y + dy, { steps: 20 });
  await page.mouse.up();
  await settled(page);
}

/** The center of a node's box on screen. */
export function center(n: NodeInfo): { x: number; y: number } {
  return { x: n.x + n.w / 2, y: n.y + n.h / 2 };
}

/** A node that is fully on screen, so the pointer can reach it. */
export function onScreen(all: NodeInfo[], viewport = { width: 1280, height: 800 }): NodeInfo[] {
  return all.filter((n) => n.x > 0 && n.y > 40 && n.x + n.w < viewport.width && n.y + n.h < viewport.height);
}

/** The overlay's dialog and its panel (crates/app/src/overlay.rs). */
export const overlayDialog = (page: Page) => page.locator('dialog.overlay');
export const panel = (page: Page) => page.locator('.overlay-panel');

/** Waits until the overlay has finished opening or closing. */
export async function overlayPhase(page: Page, phase: 'open' | 'closed'): Promise<void> {
  await expect(overlayDialog(page)).toHaveAttribute('data-phase', phase, { timeout: 10_000 });
}

/** Clicks a node that is on screen and waits for its overlay to open. */
export async function openNode(page: Page, id: string): Promise<void> {
  const n = await node(page, id);
  const at = center(n);
  await page.mouse.click(at.x, at.y);
  await overlayPhase(page, 'open');
}

/** What the bundle says about a graph (the JSON `cg bundle` wrote). */
export interface Bundle {
  overview: { title: string; thesis: string | null; categories: Record<string, string> };
  timeline: boolean;
  nodes: {
    id: string;
    title: string;
    kind: 'major' | 'minor';
    category: string | null;
    date: { start: number; end: number } | null;
    sources: string[];
  }[];
  edges: { source: string; target: string; strength: 'weak' | 'moderate' | 'strong' }[];
}

export async function bundle(page: Page, graph: string): Promise<Bundle> {
  const response = await page.request.get(`/graphs/${graph}.json`);
  return response.json();
}

/** Where the canvas starts, in CSS pixels from the window's left: the sidebar's width while it is open. */
export const canvasLeft = (page: Page) =>
  page.locator('canvas.graph-canvas').evaluate((c) => c.getBoundingClientRect().left);

/** The sidebar and the pieces the scenarios use. */
export const sidebar = (page: Page) => page.locator('aside.sidebar');
export const indexEntries = (page: Page) => page.locator('.index-item:not([hidden]) .index-entry');
