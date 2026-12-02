// Deterministic DAG auto-layout, node/port geometry, viewport coordinate transforms,
// and cubic Bezier curve math for `tinto_components_nodeeditor`.

import type { GraphNode, NodeGraph, Point2D, ViewportState } from "./types";

export const NODE_WIDTH = 232;
export const NODE_HEADER_HEIGHT = 34;
export const NODE_BODY_PADDING_Y = 8;
export const NODE_PORT_ROW_HEIGHT = 30;
export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 2.0;

export interface AutoLayoutOptions {
  columnGap?: number;
  rowGap?: number;
  originX?: number;
  originY?: number;
}

export interface CubicBezierGeometry {
  start: Point2D;
  cp1: Point2D;
  cp2: Point2D;
  end: Point2D;
  midpoint: Point2D;
}

/** Clamps a zoom factor into the supported `[0.25, 2.0]` range. */
export function clampZoom(zoom: number): number {
  if (!Number.isFinite(zoom)) {
    return 1;
  }
  return Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, zoom));
}

/** Converts a point in viewport-local screen coordinates into graph world coordinates. */
export function screenToGraph(point: Point2D, viewport: ViewportState): Point2D {
  const z = clampZoom(viewport.zoom);
  return {
    x: (point.x - viewport.panX) / z,
    y: (point.y - viewport.panY) / z,
  };
}

/** Converts a point in graph world coordinates into viewport-local screen coordinates. */
export function graphToScreen(point: Point2D, viewport: ViewportState): Point2D {
  const z = clampZoom(viewport.zoom);
  return {
    x: point.x * z + viewport.panX,
    y: point.y * z + viewport.panY,
  };
}

/** Zooms around a focal point in viewport-local screen coordinates, keeping that graph point fixed. */
export function zoomViewportAt(
  viewport: ViewportState,
  nextZoom: number,
  focalScreen: Point2D,
): ViewportState {
  const clamped = clampZoom(nextZoom);
  const graphAnchor = screenToGraph(focalScreen, viewport);
  return {
    zoom: clamped,
    panX: focalScreen.x - graphAnchor.x * clamped,
    panY: focalScreen.y - graphAnchor.y * clamped,
  };
}

/** Orders a node's ports into deterministic row order: outputs first, then inputs. */
export function orderedNodePorts(node: GraphNode) {
  const outputs = node.ports.filter((p) => p.direction === "out");
  const inputs = node.ports.filter((p) => p.direction === "in");
  return { outputs, inputs };
}

/** Computes the deterministic rendered height of a node card in graph units. */
export function estimateNodeHeight(node: GraphNode): number {
  const portCount = Math.max(1, node.ports.length);
  return NODE_HEADER_HEIGHT + NODE_BODY_PADDING_Y * 2 + portCount * NODE_PORT_ROW_HEIGHT;
}

/** Computes the exact graph-space anchor center of a port dot on `node`. */
export function getPortPosition(node: GraphNode, portId: string): Point2D | null {
  const { outputs, inputs } = orderedNodePorts(node);
  const outIndex = outputs.findIndex((p) => p.id === portId);
  if (outIndex >= 0) {
    return {
      x: node.x + NODE_WIDTH,
      y:
        node.y +
        NODE_HEADER_HEIGHT +
        NODE_BODY_PADDING_Y +
        outIndex * NODE_PORT_ROW_HEIGHT +
        NODE_PORT_ROW_HEIGHT / 2,
    };
  }
  const inIndex = inputs.findIndex((p) => p.id === portId);
  if (inIndex >= 0) {
    const rowIndex = outputs.length + inIndex;
    return {
      x: node.x,
      y:
        node.y +
        NODE_HEADER_HEIGHT +
        NODE_BODY_PADDING_Y +
        rowIndex * NODE_PORT_ROW_HEIGHT +
        NODE_PORT_ROW_HEIGHT / 2,
    };
  }
  return null;
}

/** Computes smooth horizontal-tangent cubic Bezier control points and exact `t = 0.5` midpoint. */
export function computeBezierPoints(start: Point2D, end: Point2D): CubicBezierGeometry {
  const dx = Math.abs(end.x - start.x);
  const handle = Math.max(48, Math.min(180, dx * 0.5));
  const cp1: Point2D = { x: start.x + handle, y: start.y };
  const cp2: Point2D = { x: end.x - handle, y: end.y };
  const midpoint: Point2D = {
    x: 0.125 * (start.x + 3 * cp1.x + 3 * cp2.x + end.x),
    y: 0.125 * (start.y + 3 * cp1.y + 3 * cp2.y + end.y),
  };
  return { start, cp1, cp2, end, midpoint };
}

/** Evaluates a cubic Bezier curve at parameter `t` in `[0, 1]`. */
export function evaluateBezier(curve: CubicBezierGeometry, t: number): Point2D {
  const u = 1 - t;
  const tt = t * t;
  const uu = u * u;
  const uuu = uu * u;
  const ttt = tt * t;
  return {
    x: uuu * curve.start.x + 3 * uu * t * curve.cp1.x + 3 * u * tt * curve.cp2.x + ttt * curve.end.x,
    y: uuu * curve.start.y + 3 * uu * t * curve.cp1.y + 3 * u * tt * curve.cp2.y + ttt * curve.end.y,
  };
}

/** Approximates the minimum Euclidean distance from `point` to a cubic Bezier wire. */
export function distanceToBezier(
  point: Point2D,
  start: Point2D,
  end: Point2D,
  samples = 24,
): number {
  const curve = computeBezierPoints(start, end);
  let bestSq = Number.POSITIVE_INFINITY;
  let prev = curve.start;
  for (let i = 1; i <= samples; i++) {
    const curr = evaluateBezier(curve, i / samples);
    const dSq = pointToSegmentDistanceSq(point, prev, curr);
    if (dSq < bestSq) {
      bestSq = dSq;
    }
    prev = curr;
  }
  return Math.sqrt(bestSq);
}

function pointToSegmentDistanceSq(p: Point2D, a: Point2D, b: Point2D): number {
  const abx = b.x - a.x;
  const aby = b.y - a.y;
  const lenSq = abx * abx + aby * aby;
  if (lenSq <= 1e-6) {
    const dx = p.x - a.x;
    const dy = p.y - a.y;
    return dx * dx + dy * dy;
  }
  const t = Math.max(0, Math.min(1, ((p.x - a.x) * abx + (p.y - a.y) * aby) / lenSq));
  const projX = a.x + t * abx;
  const projY = a.y + t * aby;
  const dx = p.x - projX;
  const dy = p.y - projY;
  return dx * dx + dy * dy;
}

/** Returns true when two node rectangles overlap (with optional margin). */
export function nodesOverlap(a: GraphNode, b: GraphNode, margin = 0): boolean {
  const aH = estimateNodeHeight(a);
  const bH = estimateNodeHeight(b);
  return (
    a.x < b.x + NODE_WIDTH + margin &&
    a.x + NODE_WIDTH + margin > b.x &&
    a.y < b.y + bH + margin &&
    a.y + aH + margin > b.y
  );
}

/** Returns true when a graph has multiple nodes with unset/overlapping coordinates. */
export function needsAutoLayout(graph: NodeGraph): boolean {
  if (graph.nodes.length <= 1) {
    return false;
  }
  const allZero = graph.nodes.every((n) => n.x === 0 && n.y === 0);
  if (allZero) {
    return true;
  }
  for (let i = 0; i < graph.nodes.length; i++) {
    for (let j = i + 1; j < graph.nodes.length; j++) {
      if (nodesOverlap(graph.nodes[i], graph.nodes[j])) {
        return true;
      }
    }
  }
  return false;
}

/**
 * Deterministic layered DAG auto-layout.
 *
 * Assigns each node a left-to-right topological layer (longest incoming path depth),
 * orders nodes inside each layer by upstream barycenter to reduce wire crossings,
 * and stacks cards vertically with generous padding so zero cards overlap.
 */
export function autoLayoutGraph(graph: NodeGraph, options?: AutoLayoutOptions): NodeGraph {
  if (graph.nodes.length === 0) {
    return { nodes: [], edges: [...graph.edges] };
  }

  const columnGap = options?.columnGap ?? 96;
  const rowGap = options?.rowGap ?? 36;
  const originX = options?.originX ?? 48;
  const originY = options?.originY ?? 48;

  const nodeIds = new Set(graph.nodes.map((n) => n.id));
  const originalIndex = new Map<string, number>();
  graph.nodes.forEach((n, idx) => originalIndex.set(n.id, idx));

  const incoming = new Map<string, string[]>();
  const outgoing = new Map<string, string[]>();
  for (const node of graph.nodes) {
    incoming.set(node.id, []);
    outgoing.set(node.id, []);
  }
  for (const edge of graph.edges) {
    if (!nodeIds.has(edge.fromNode) || !nodeIds.has(edge.toNode) || edge.fromNode === edge.toNode) {
      continue;
    }
    incoming.get(edge.toNode)?.push(edge.fromNode);
    outgoing.get(edge.fromNode)?.push(edge.toNode);
  }

  // Kahn's topological pass + longest-path layering (defensive against malformed cyclic input).
  const inDegree = new Map<string, number>();
  for (const node of graph.nodes) {
    inDegree.set(node.id, incoming.get(node.id)?.length ?? 0);
  }
  const layerOf = new Map<string, number>();
  const queue: string[] = [];
  for (const node of graph.nodes) {
    if ((inDegree.get(node.id) ?? 0) === 0) {
      layerOf.set(node.id, 0);
      queue.push(node.id);
    }
  }

  const processed = new Set<string>();
  while (queue.length > 0) {
    const id = queue.shift()!;
    if (processed.has(id)) {
      continue;
    }
    processed.add(id);
    const currentLayer = layerOf.get(id) ?? 0;
    for (const next of outgoing.get(id) ?? []) {
      const candidate = currentLayer + 1;
      if (candidate > (layerOf.get(next) ?? 0)) {
        layerOf.set(next, candidate);
      }
      const nextDeg = (inDegree.get(next) ?? 1) - 1;
      inDegree.set(next, nextDeg);
      if (nextDeg <= 0 && !processed.has(next)) {
        queue.push(next);
      }
    }
  }

  // Any remaining nodes (only possible if caller passed a cyclic graph) get placed deterministically.
  let maxLayer = 0;
  for (const depth of layerOf.values()) {
    if (depth > maxLayer) {
      maxLayer = depth;
    }
  }
  for (const node of graph.nodes) {
    if (!layerOf.has(node.id)) {
      const preds = incoming.get(node.id) ?? [];
      let fallbackLayer = 0;
      for (const pred of preds) {
        const pl = layerOf.get(pred);
        if (pl !== undefined && pl + 1 > fallbackLayer) {
          fallbackLayer = pl + 1;
        }
      }
      layerOf.set(node.id, fallbackLayer);
      if (fallbackLayer > maxLayer) {
        maxLayer = fallbackLayer;
      }
    }
  }

  const layers: GraphNode[][] = Array.from({ length: maxLayer + 1 }, () => []);
  for (const node of graph.nodes) {
    const layer = layerOf.get(node.id) ?? 0;
    layers[layer].push(node);
  }

  // Order within each layer using upstream barycenter, preserving original index on ties.
  const orderInLayer = new Map<string, number>();
  for (let layerIdx = 0; layerIdx < layers.length; layerIdx++) {
    const column = layers[layerIdx];
    column.sort((a, b) => {
      const ba = barycenter(a.id, incoming, orderInLayer);
      const bb = barycenter(b.id, incoming, orderInLayer);
      if (ba !== null && bb !== null && ba !== bb) {
        return ba - bb;
      }
      return (originalIndex.get(a.id) ?? 0) - (originalIndex.get(b.id) ?? 0);
    });
    column.forEach((node, idx) => orderInLayer.set(node.id, idx));
  }

  // Compute non-overlapping coordinates per column, vertically centering shorter columns.
  const columnHeights = layers.map((column) => {
    if (column.length === 0) {
      return 0;
    }
    let total = 0;
    for (let i = 0; i < column.length; i++) {
      total += estimateNodeHeight(column[i]);
      if (i > 0) {
        total += rowGap;
      }
    }
    return total;
  });
  const tallestColumn = Math.max(0, ...columnHeights);

  const placed = new Map<string, Point2D>();
  for (let layerIdx = 0; layerIdx < layers.length; layerIdx++) {
    const column = layers[layerIdx];
    const x = originX + layerIdx * (NODE_WIDTH + columnGap);
    let y = originY + Math.round((tallestColumn - columnHeights[layerIdx]) / 2);
    for (const node of column) {
      placed.set(node.id, { x, y });
      y += estimateNodeHeight(node) + rowGap;
    }
  }

  return {
    nodes: graph.nodes.map((node) => {
      const pos = placed.get(node.id);
      return pos ? { ...node, x: pos.x, y: pos.y } : { ...node };
    }),
    edges: [...graph.edges],
  };
}

function barycenter(
  nodeId: string,
  incoming: Map<string, string[]>,
  orderInLayer: Map<string, number>,
): number | null {
  const preds = incoming.get(nodeId) ?? [];
  let sum = 0;
  let count = 0;
  for (const pred of preds) {
    const ord = orderInLayer.get(pred);
    if (ord !== undefined) {
      sum += ord;
      count += 1;
    }
  }
  return count > 0 ? sum / count : null;
}

/** Computes a viewport framing all nodes inside `viewportSize` with margin. */
export function computeFitViewport(
  graph: NodeGraph,
  viewportSize: { width: number; height: number },
  padding = 48,
): ViewportState {
  if (graph.nodes.length === 0 || viewportSize.width <= 0 || viewportSize.height <= 0) {
    return { panX: 0, panY: 0, zoom: 1 };
  }
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const node of graph.nodes) {
    const h = estimateNodeHeight(node);
    if (node.x < minX) minX = node.x;
    if (node.y < minY) minY = node.y;
    if (node.x + NODE_WIDTH > maxX) maxX = node.x + NODE_WIDTH;
    if (node.y + h > maxY) maxY = node.y + h;
  }
  const contentW = Math.max(1, maxX - minX);
  const contentH = Math.max(1, maxY - minY);
  const availW = Math.max(64, viewportSize.width - padding * 2);
  const availH = Math.max(64, viewportSize.height - padding * 2);
  const zoom = clampZoom(Math.min(1, availW / contentW, availH / contentH));
  const panX = Math.round((viewportSize.width - contentW * zoom) / 2 - minX * zoom);
  const panY = Math.round((viewportSize.height - contentH * zoom) / 2 - minY * zoom);
  return { panX, panY, zoom };
}
