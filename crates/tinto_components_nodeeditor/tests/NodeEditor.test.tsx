// Unit and headless UI tests for `tinto_components_nodeeditor`.
import { describe, expect, open, test } from "nsh/test";
import {
  arePortsCompatible,
  autoLayoutGraph,
  canConnectPorts,
  computeBezierPoints,
  distanceToBezier,
  graphToScreen,
  nodesOverlap,
  screenToGraph,
  wouldCreateCycle,
  zoomViewportAt,
  type NodeGraph,
} from "tinto_components_nodeeditor";

describe("NodeEditor pure graph helpers", () => {
  test("arePortsCompatible allows matching, any, and enum->string while rejecting mismatches", () => {
    expect(arePortsCompatible("string", "string")).toBe(true);
    expect(arePortsCompatible("number", "number")).toBe(true);
    expect(arePortsCompatible("boolean", "boolean")).toBe(true);
    expect(arePortsCompatible("any", "number")).toBe(true);
    expect(arePortsCompatible("string", "any")).toBe(true);
    expect(arePortsCompatible("enum", "string")).toBe(true);

    expect(arePortsCompatible("string", "number")).toBe(false);
    expect(arePortsCompatible("boolean", "number")).toBe(false);
    expect(arePortsCompatible("array", "boolean")).toBe(false);
    expect(arePortsCompatible("object", "string")).toBe(false);
  });

  test("wouldCreateCycle detects self-loops, direct cycles, and transitive cycles", () => {
    const dag: NodeGraph = {
      nodes: [
        { id: "a", kind: "prop", title: "A", x: 0, y: 0, ports: [] },
        { id: "b", kind: "math", title: "B", x: 0, y: 0, ports: [] },
        { id: "c", kind: "output", title: "C", x: 0, y: 0, ports: [] },
        { id: "d", kind: "prop", title: "D", x: 0, y: 0, ports: [] },
      ],
      edges: [
        { id: "e1", fromNode: "a", fromPort: "out", toNode: "b", toPort: "in" },
        { id: "e2", fromNode: "b", fromPort: "out", toNode: "c", toPort: "in" },
      ],
    };

    expect(wouldCreateCycle(dag, "a", "a")).toBe(true);
    expect(wouldCreateCycle(dag, "b", "a")).toBe(true);
    expect(wouldCreateCycle(dag, "c", "a")).toBe(true);
    expect(wouldCreateCycle(dag, "a", "c")).toBe(false);
    expect(wouldCreateCycle(dag, "d", "a")).toBe(false);
    expect(wouldCreateCycle(dag, "c", "d")).toBe(false);
  });

  test("canConnectPorts validates port directions, types, duplicates, and cycles", () => {
    const graph: NodeGraph = {
      nodes: [
        {
          id: "a",
          kind: "prop",
          title: "A",
          x: 0,
          y: 0,
          ports: [
            { id: "out", label: "Out", type: "number", direction: "out" },
            { id: "in", label: "In", type: "number", direction: "in" },
          ],
        },
        {
          id: "b",
          kind: "math",
          title: "B",
          x: 0,
          y: 0,
          ports: [
            { id: "out", label: "Out", type: "number", direction: "out" },
            { id: "in", label: "In", type: "number", direction: "in" },
            { id: "text", label: "Text", type: "string", direction: "in" },
          ],
        },
      ],
      edges: [{ id: "e1", fromNode: "a", fromPort: "out", toNode: "b", toPort: "in" }],
    };

    expect(canConnectPorts(graph, "a", "out", "b", "in")).toEqual({
      ok: false,
      reason: "duplicate",
    });
    expect(canConnectPorts(graph, "a", "out", "b", "text")).toEqual({
      ok: false,
      reason: "type-mismatch",
    });
    expect(canConnectPorts(graph, "b", "out", "a", "in")).toEqual({
      ok: false,
      reason: "cycle",
    });
    expect(canConnectPorts(graph, "a", "in", "b", "in")).toEqual({
      ok: false,
      reason: "same-direction",
    });
  });

  test("autoLayoutGraph lays out a branching DAG left-to-right with zero overlapping nodes", () => {
    const raw: NodeGraph = {
      nodes: [
        {
          id: "in1",
          kind: "prop",
          title: "Input 1",
          x: 0,
          y: 0,
          ports: [{ id: "o", label: "Out", type: "number", direction: "out" }],
        },
        {
          id: "in2",
          kind: "prop",
          title: "Input 2",
          x: 0,
          y: 0,
          ports: [{ id: "o", label: "Out", type: "number", direction: "out" }],
        },
        {
          id: "add",
          kind: "math",
          title: "Add",
          x: 0,
          y: 0,
          ports: [
            { id: "o", label: "Sum", type: "number", direction: "out" },
            { id: "a", label: "A", type: "number", direction: "in" },
            { id: "b", label: "B", type: "number", direction: "in" },
          ],
        },
        {
          id: "cmp",
          kind: "compare",
          title: "Compare",
          x: 0,
          y: 0,
          ports: [
            { id: "o", label: "Ok", type: "boolean", direction: "out" },
            { id: "v", label: "Val", type: "number", direction: "in" },
          ],
        },
        {
          id: "out",
          kind: "output",
          title: "Output",
          x: 0,
          y: 0,
          ports: [{ id: "v", label: "Val", type: "boolean", direction: "in" }],
        },
      ],
      edges: [
        { id: "e1", fromNode: "in1", fromPort: "o", toNode: "add", toPort: "a" },
        { id: "e2", fromNode: "in2", fromPort: "o", toNode: "add", toPort: "b" },
        { id: "e3", fromNode: "add", fromPort: "o", toNode: "cmp", toPort: "v" },
        { id: "e4", fromNode: "cmp", fromPort: "o", toNode: "out", toPort: "v" },
      ],
    };

    const laid = autoLayoutGraph(raw);
    const byId = new Map(laid.nodes.map((n) => [n.id, n]));

    // Upstream nodes sit strictly left of downstream nodes.
    expect(byId.get("in1")!.x).toBeLessThan(byId.get("add")!.x);
    expect(byId.get("in2")!.x).toBeLessThan(byId.get("add")!.x);
    expect(byId.get("add")!.x).toBeLessThan(byId.get("cmp")!.x);
    expect(byId.get("cmp")!.x).toBeLessThan(byId.get("out")!.x);

    // Zero pairwise overlap.
    for (let i = 0; i < laid.nodes.length; i++) {
      for (let j = i + 1; j < laid.nodes.length; j++) {
        expect(nodesOverlap(laid.nodes[i], laid.nodes[j])).toBe(false);
      }
    }

    // Deterministic across repeated runs.
    const second = autoLayoutGraph(raw);
    expect(second).toEqual(laid);
  });

  test("coordinate transforms and Bezier geometry round-trip accurately", () => {
    const vp = { panX: 120, panY: -40, zoom: 1.5 };
    const graphPt = { x: 200, y: 150 };
    const screenPt = graphToScreen(graphPt, vp);
    const back = screenToGraph(screenPt, vp);
    expect(Math.abs(back.x - graphPt.x)).toBeLessThan(1e-6);
    expect(Math.abs(back.y - graphPt.y)).toBeLessThan(1e-6);

    const zoomed = zoomViewportAt(vp, 0.75, { x: 400, y: 300 });
    expect(zoomed.zoom).toBe(0.75);
    const beforeAnchor = screenToGraph({ x: 400, y: 300 }, vp);
    const afterAnchor = screenToGraph({ x: 400, y: 300 }, zoomed);
    expect(Math.abs(beforeAnchor.x - afterAnchor.x)).toBeLessThan(1e-6);
    expect(Math.abs(beforeAnchor.y - afterAnchor.y)).toBeLessThan(1e-6);

    const curve = computeBezierPoints({ x: 0, y: 0 }, { x: 200, y: 100 });
    expect(distanceToBezier(curve.midpoint, curve.start, curve.end)).toBeLessThan(1);
    expect(distanceToBezier({ x: 100, y: 300 }, curve.start, curve.end)).toBeGreaterThan(100);
  });
});

describe("NodeEditor headless UI interactions", () => {
  test("renders nodes and live wire preview badge, and supports adding a node from palette", async () => {
    const app = await open("./App.tsx", { width: 1000, height: 640 });
    await app.waitFor("id:node-editor");

    expect(app.shows("id:node-card-n-a")).toBe(true);
    expect(app.shows("id:node-card-n-b")).toBe(true);
    expect(app.shows("id:node-edge-preview-e-ab")).toBe(true);
    expect(app.texts()).toContain("42");

    // Open searchable palette, filter, and add Compare node.
    await app.press("id:node-editor-add");
    await app.waitFor("id:node-palette");
    await app.type("id:node-palette-search", "Comp");
    await app.waitFor("id:node-palette-item-compare");
    expect(app.shows("id:node-palette-item-template")).toBe(false);

    await app.press("id:node-palette-item-compare");
    await app.waitUntil(() => app.texts().some((t) => t.startsWith("nodes:4|edges:1|")));
    expect(app.shows("id:node-palette")).toBe(false);
  });

  test("dragging a node updates onLayoutChange with new coordinates", async () => {
    const app = await open("./App.tsx", { width: 1000, height: 640 });
    await app.waitFor("id:node-header-n-a");

    await app.drag("id:node-header-n-a", { x: 90, y: 50 });
    await app.waitUntil(() =>
      app.texts().some((t) => t.startsWith("layout:n-a=") && t !== "layout:n-a=40,80"),
    );
  });

  test("connects compatible ports, rejects cycles and type mismatches, and deletes edges and nodes", async () => {
    const app = await open("./App.tsx", { width: 1000, height: 640 });
    await app.waitFor("id:node-editor");

    // 1. Cycle rejection: Beta.out -> Alpha.in would create cycle A -> B -> A.
    await app.press("id:node-port-n-b-out");
    await app.press("id:node-port-n-a-in");
    await app.waitFor("id:node-editor-notice");
    expect(app.texts()).toContain("Cannot connect: cycles are not allowed");
    expect(app.texts().some((t) => t.startsWith("nodes:3|edges:1|"))).toBe(true);

    // 2. Type mismatch rejection: Gamma.out (string) -> Beta.factor (number).
    await app.press("id:node-port-n-c-out");
    await app.press("id:node-port-n-b-factor");
    await app.waitFor("id:node-editor-notice");
    expect(app.texts()).toContain("Cannot connect: incompatible port types");
    expect(app.texts().some((t) => t.startsWith("nodes:3|edges:1|"))).toBe(true);

    // 3. Valid connection: Alpha.out (number) -> Beta.factor (number).
    await app.press("id:node-port-n-a-out");
    await app.press("id:node-port-n-b-factor");
    await app.waitUntil(() => app.texts().some((t) => t.startsWith("nodes:3|edges:2|")));

    // 4. Select and delete original edge e-ab.
    await app.press("id:node-edge-e-ab");
    await app.waitFor("id:node-edge-delete-e-ab");
    await app.press("id:node-edge-delete-e-ab");
    await app.waitUntil(() => app.texts().some((t) => t.startsWith("nodes:3|edges:1|")));

    // 5. Inline literal edit on unconnected boolean port (Gamma.flag).
    await app.press("id:node-input-n-c-flag");
    await app.waitUntil(() => app.texts().some((t) => t.includes("flag:true")));

    // 6. Delete node Beta (also removes its incident edge).
    await app.press("id:node-delete-n-b");
    await app.waitUntil(() => app.texts().some((t) => t.startsWith("nodes:2|edges:0|")));
  });

  test("readOnly mode hides mutation controls", async () => {
    const app = await open("./App.tsx", { width: 1000, height: 640 });
    await app.waitFor("id:node-editor-add");

    await app.press("id:harness-toggle-readonly");
    await app.waitUntil(() => !app.shows("id:node-editor-add"));
    expect(app.shows("id:node-delete-n-a")).toBe(false);
    expect(app.shows("id:node-editor-auto-layout")).toBe(false);
  });
});
