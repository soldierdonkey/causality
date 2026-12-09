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
};

declare global {
  interface Window {
    __cgTest?: Hooks;
  }
}

/** Opens a graph in a fresh page load and waits for its first frame. (The
 * app reads the hash only on load until M6's router, so going from one
 * `#/graph` to another needs a real navigation.) */
export async function openGraph(page: Page, graph?: string, query = ''): Promise<void> {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto('about:blank');
  await page.goto(`/${query}${graph ? `#/${graph}` : ''}`);
  await page.waitForFunction(() => window.__cgTest?.ready() === true, undefined, { timeout: 20_000 });
  expect(errors).toEqual([]);
}

export const nodes = (page: Page) => page.evaluate(() => window.__cgTest!.nodes());
export const edges = (page: Page) => page.evaluate(() => window.__cgTest!.edges());
export const camera = (page: Page) => page.evaluate(() => window.__cgTest!.camera());
export const frames = (page: Page) => page.evaluate(() => window.__cgTest!.frames());

/** The center of a node's box on screen. */
export function center(n: NodeInfo): { x: number; y: number } {
  return { x: n.x + n.w / 2, y: n.y + n.h / 2 };
}

/** A node that is fully on screen, so the pointer can reach it. */
export function onScreen(all: NodeInfo[], viewport = { width: 1280, height: 800 }): NodeInfo[] {
  return all.filter((n) => n.x > 0 && n.y > 40 && n.x + n.w < viewport.width && n.y + n.h < viewport.height);
}
