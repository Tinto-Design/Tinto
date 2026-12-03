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

/** Token names used by port dots, wires, and node category accents (`tinto.nodeeditor.*`). */
export type PortColorRole =
  | "tinto.nodeeditor.port.string"
  | "tinto.nodeeditor.port.number"
  | "tinto.nodeeditor.port.boolean"
  | "tinto.nodeeditor.port.enum"
  | "tinto.nodeeditor.port.array"
  | "tinto.nodeeditor.port.object"
  | "tinto.nodeeditor.port.any";

export interface PortVisualTheme {
  roleName: PortColorRole;
  dotBgClass: string;
  dotBorderClass: string;
  textClass: string;
}

export const PORT_TYPE_VISUALS: Record<PortType, PortVisualTheme> = {
  string: {
    roleName: "tinto.nodeeditor.port.string",
    dotBgClass: "bg-(--tinto.nodeeditor.port.string)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.string)",
    textClass: "text-(--tinto.nodeeditor.port.string)",
  },
  number: {
    roleName: "tinto.nodeeditor.port.number",
    dotBgClass: "bg-(--tinto.nodeeditor.port.number)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.number)",
    textClass: "text-(--tinto.nodeeditor.port.number)",
  },
  boolean: {
    roleName: "tinto.nodeeditor.port.boolean",
    dotBgClass: "bg-(--tinto.nodeeditor.port.boolean)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.boolean)",
    textClass: "text-(--tinto.nodeeditor.port.boolean)",
  },
  enum: {
    roleName: "tinto.nodeeditor.port.enum",
    dotBgClass: "bg-(--tinto.nodeeditor.port.enum)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.enum)",
    textClass: "text-(--tinto.nodeeditor.port.enum)",
  },
  array: {
    roleName: "tinto.nodeeditor.port.array",
    dotBgClass: "bg-(--tinto.nodeeditor.port.array)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.array)",
    textClass: "text-(--tinto.nodeeditor.port.array)",
  },
  object: {
    roleName: "tinto.nodeeditor.port.object",
    dotBgClass: "bg-(--tinto.nodeeditor.port.object)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.object)",
    textClass: "text-(--tinto.nodeeditor.port.object)",
  },
  any: {
    roleName: "tinto.nodeeditor.port.any",
    dotBgClass: "bg-(--tinto.nodeeditor.port.any)",
    dotBorderClass: "border-(--tinto.nodeeditor.port.any)",
    textClass: "text-(--tinto.nodeeditor.text-muted)",
  },
};

/** Maps a node kind or palette category to a `tinto.nodeeditor.*` accent bar class. */
export function nodeAccentClass(kind: string, category?: string): string {
  const key = (category ?? kind).toLowerCase();
  if (key.includes("input") || key.includes("prop") || key.includes("source") || key.includes("literal")) {
    return "bg-(--tinto.nodeeditor.port.number)";
  }
  if (key.includes("output") || key.includes("result") || key.includes("sink")) {
    return "bg-(--tinto.nodeeditor.port.string)";
  }
  if (key.includes("logic") || key.includes("compare") || key.includes("condition") || key.includes("ternary")) {
    return "bg-(--tinto.nodeeditor.port.boolean)";
  }
  if (key.includes("string") || key.includes("template") || key.includes("text") || key.includes("format")) {
    return "bg-(--tinto.nodeeditor.port.enum)";
  }
  if (key.includes("math") || key.includes("number")) {
    return "bg-(--tinto.nodeeditor.port.number)";
  }
  if (key.includes("error") || key.includes("coalesce") || key.includes("fallback")) {
    return "bg-(--tinto.nodeeditor.port.array)";
  }
  return "bg-(--tinto.nodeeditor.port.any)";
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
