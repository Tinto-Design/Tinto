// Core data contracts, port-type compatibility, cycle detection, and theme-role mappings
// for `tinto_components_nodeeditor`.

export type PortType = "string" | "number" | "boolean" | "enum" | "array" | "object" | "any";

export interface NodePortDef {
  id: string;
  label: string;
  type: PortType;
  direction: "in" | "out";
  defaultValue?: unknown;
  enumValues?: string[];
}

export interface GraphNode {
  id: string;
  kind: string;
  title: string;
  x: number;
  y: number;
  data?: Record<string, unknown>;
  ports: NodePortDef[];
}

export interface GraphEdge {
  id: string;
  fromNode: string;
  fromPort: string;
  toNode: string;
  toPort: string;
  livePreview?: string;
}

export interface NodeGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface NodePaletteItem {
  kind: string;
  category: string;
  label: string;
  description?: string;
  defaultPorts: NodePortDef[];
  defaultData?: Record<string, unknown>;
}

export interface NodeEditorProps {
  graph: NodeGraph;
  palette: NodePaletteItem[];
  readOnly?: boolean;
  onChange: (next: NodeGraph) => void;
  onLayoutChange?: (positions: Record<string, { x: number; y: number }>) => void;
}

export interface Point2D {
  x: number;
  y: number;
}

export interface ViewportState {
  panX: number;
  panY: number;
  zoom: number;
}

export interface PortRef {
  nodeId: string;
  portId: string;
}

export interface PendingWire {
  fromNode: string;
  fromPort: string;
  fromType: PortType;
  start: Point2D;
  current: Point2D;
  target: {
    nodeId: string;
    portId: string;
    valid: boolean;
    reason?: ConnectionRejectionReason;
  } | null;
}

export type ConnectionRejectionReason =
  | "missing-port"
  | "same-direction"
  | "type-mismatch"
  | "cycle"
  | "duplicate";

export type ConnectionCheck =
  | { ok: true }
  | { ok: false; reason: ConnectionRejectionReason };

/** Theme role names used by port dots, wires, and node category accents (strictly from Tinto roles). */
export type PortColorRole =
  | "intent-success-accent"
  | "intent-primary-accent"
  | "intent-alerts-warning-accent"
  | "intent-alerts-info-accent"
  | "intent-danger-accent"
  | "intent-alerts-success-accent"
  | "intent-neutral-accent";

export interface PortVisualTheme {
  roleName: PortColorRole;
  dotBgClass: string;
  dotBorderClass: string;
  textClass: string;
}

export const PORT_TYPE_VISUALS: Record<PortType, PortVisualTheme> = {
  string: {
    roleName: "intent-success-accent",
    dotBgClass: "bg-intent-success-bg",
    dotBorderClass: "border-intent-success-accent",
    textClass: "text-surface-text-success",
  },
  number: {
    roleName: "intent-primary-accent",
    dotBgClass: "bg-intent-primary-bg",
    dotBorderClass: "border-intent-primary-accent",
    textClass: "text-surface-link",
  },
  boolean: {
    roleName: "intent-alerts-warning-accent",
    dotBgClass: "bg-intent-alerts-warning-bg",
    dotBorderClass: "border-intent-alerts-warning-accent",
    textClass: "text-surface-text-warning",
  },
  enum: {
    roleName: "intent-alerts-info-accent",
    dotBgClass: "bg-intent-alerts-info-bg",
    dotBorderClass: "border-intent-alerts-info-accent",
    textClass: "text-surface-text-info",
  },
  array: {
    roleName: "intent-danger-accent",
    dotBgClass: "bg-intent-danger-bg",
    dotBorderClass: "border-intent-danger-accent",
    textClass: "text-surface-text-danger",
  },
  object: {
    roleName: "intent-alerts-success-accent",
    dotBgClass: "bg-intent-alerts-success-bg",
    dotBorderClass: "border-intent-alerts-success-accent",
    textClass: "text-surface-text-success",
  },
  any: {
    roleName: "intent-neutral-accent",
    dotBgClass: "bg-intent-neutral-bg-strong",
    dotBorderClass: "border-intent-neutral-accent",
    textClass: "text-surface-text-muted",
  },
};

/** Maps a node kind or palette category to a semantic Tinto accent bar class. */
export function nodeAccentClass(kind: string, category?: string): string {
  const key = (category ?? kind).toLowerCase();
  if (key.includes("input") || key.includes("prop") || key.includes("source") || key.includes("literal")) {
    return "bg-intent-primary-bg";
  }
  if (key.includes("output") || key.includes("result") || key.includes("sink")) {
    return "bg-intent-success-bg";
  }
  if (key.includes("logic") || key.includes("compare") || key.includes("condition") || key.includes("ternary")) {
    return "bg-intent-alerts-warning-bg";
  }
  if (key.includes("string") || key.includes("template") || key.includes("text") || key.includes("format")) {
    return "bg-intent-alerts-info-bg";
  }
  if (key.includes("math") || key.includes("number")) {
    return "bg-intent-primary-accent";
  }
  if (key.includes("error") || key.includes("coalesce") || key.includes("fallback")) {
    return "bg-intent-danger-bg";
  }
  return "bg-intent-neutral-bg-strong";
}

/**
 * Returns true when an output port of `fromType` may connect into an input port of `toType`.
 * `"any"` is compatible in either direction; `"enum"` outputs may also feed `"string"` inputs.
 */
export function arePortsCompatible(fromType: PortType, toType: PortType): boolean {
  if (fromType === "any" || toType === "any") {
    return true;
  }
  if (fromType === toType) {
    return true;
  }
  if (fromType === "enum" && toType === "string") {
    return true;
  }
  return false;
}

/**
 * Returns true if adding a directed edge `fromNode -> toNode` would introduce a cycle in `graph`.
 */
export function wouldCreateCycle(graph: NodeGraph, fromNode: string, toNode: string): boolean {
  if (fromNode === toNode) {
    return true;
  }
  const outgoing = new Map<string, string[]>();
  for (const edge of graph.edges) {
    const list = outgoing.get(edge.fromNode);
    if (list) {
      list.push(edge.toNode);
    } else {
      outgoing.set(edge.fromNode, [edge.toNode]);
    }
  }
  const visited = new Set<string>();
  const stack: string[] = [toNode];
  while (stack.length > 0) {
    const current = stack.pop();
    if (!current || visited.has(current)) {
      continue;
    }
    if (current === fromNode) {
      return true;
    }
    visited.add(current);
    const nextNodes = outgoing.get(current);
    if (nextNodes) {
      for (const next of nextNodes) {
        if (!visited.has(next)) {
          stack.push(next);
        }
      }
    }
  }
  return false;
}

/** Looks up a port definition on a node inside `graph`. */
export function findNodePort(
  graph: NodeGraph,
  nodeId: string,
  portId: string,
): { node: GraphNode; port: NodePortDef } | null {
  const node = graph.nodes.find((n) => n.id === nodeId);
  if (!node) {
    return null;
  }
  const port = node.ports.find((p) => p.id === portId);
  if (!port) {
    return null;
  }
  return { node, port };
}

/** Validates whether an edge from `(fromNode, fromPort)` to `(toNode, toPort)` is legal. */
export function canConnectPorts(
  graph: NodeGraph,
  fromNode: string,
  fromPort: string,
  toNode: string,
  toPort: string,
): ConnectionCheck {
  const source = findNodePort(graph, fromNode, fromPort);
  const target = findNodePort(graph, toNode, toPort);
  if (!source || !target) {
    return { ok: false, reason: "missing-port" };
  }
  if (source.port.direction !== "out" || target.port.direction !== "in") {
    return { ok: false, reason: "same-direction" };
  }
  if (!arePortsCompatible(source.port.type, target.port.type)) {
    return { ok: false, reason: "type-mismatch" };
  }
  if (wouldCreateCycle(graph, fromNode, toNode)) {
    return { ok: false, reason: "cycle" };
  }
  const duplicate = graph.edges.some(
    (e) =>
      e.fromNode === fromNode &&
      e.fromPort === fromPort &&
      e.toNode === toNode &&
      e.toPort === toPort,
  );
  if (duplicate) {
    return { ok: false, reason: "duplicate" };
  }
  return { ok: true };
}
