// Interactive visual node graph editor component for Tinto applications.
// Styled exclusively with Tinto design-system theme roles.

import {
  signal,
  Text,
  View,
  type ContextMenuEvent,
  type GestureResponderEvent,
  type KeyEvent,
  type PressEvent,
  type WheelEvent,
} from "nsh";
import { Button } from "tinto/components";
import {
  autoLayoutGraph,
  clampZoom,
  computeFitViewport,
  distanceToBezier,
  getPortPosition,
  graphToScreen,
  needsAutoLayout,
  screenToGraph,
  zoomViewportAt,
} from "./layout";
import { NodeCard } from "./NodeCard";
import { NodePalette } from "./NodePalette";
import {
  canConnectPorts,
  type ConnectionCheck,
  type GraphEdge,
  type GraphNode,
  type NodeEditorProps,
  type NodeGraph,
  type NodePaletteItem,
  type NodePortDef,
  type PendingWire,
  type Point2D,
  type ViewportState,
} from "./types";
import { WireLayer } from "./WireLayer";

const SNAP_RADIUS_GRAPH = 28;

function nextUniqueId(prefix: string, existing: Iterable<string>): string {
  const used = new Set(existing);
  let i = used.size + 1;
  while (used.has(`${prefix}-${i}`)) {
    i += 1;
  }
  return `${prefix}-${i}`;
}

export function NodeEditor(props: NodeEditorProps) {
  const viewport = signal<ViewportState>({ panX: 0, panY: 0, zoom: 1 });
  const viewportSize = signal<{ width: number; height: number }>({ width: 800, height: 520 });
  const rootOrigin = signal<Point2D>({ x: 0, y: 0 });

  const selectedNodeId = signal<string | null>(null);
  const selectedEdgeId = signal<string | null>(null);
  const localPositions = signal<Record<string, Point2D>>({});
  const pendingWire = signal<PendingWire | null>(null);
  const connectSource = signal<{ nodeId: string; portId: string } | null>(null);
  const rejectionNotice = signal<string | null>(null);

  const paletteOpen = signal(false);
  const paletteScreenPos = signal<Point2D>({ x: 16, y: 52 });
  const paletteGraphPos = signal<Point2D>({ x: 96, y: 96 });
  const spaceHeld = signal(false);

  // Per-instance transient drag state (kept inside component closure, zero module-level state).
  let activeNodeDrag: {
    nodeId: string;
    startPageX: number;
    startPageY: number;
    originX: number;
    originY: number;
    moved: boolean;
  } | null = null;

  let activePanDrag: {
    startPageX: number;
    startPageY: number;
    originPanX: number;
    originPanY: number;
  } | null = null;

  let activeWireSource: { nodeId: string; port: NodePortDef } | null = null;
  let didInitialFit = false;

  // Build effective graph combining props.graph with any local drag offsets or initial auto-layout.
  const effectiveGraph = (): NodeGraph => {
    const base = props.graph;
    const overrides = localPositions();
    const shouldSeedLayout =
      Object.keys(overrides).length === 0 && needsAutoLayout(base);
    const source = shouldSeedLayout ? autoLayoutGraph(base) : base;
    return {
      nodes: source.nodes.map((node) => {
        const pos = overrides[node.id];
        return pos ? { ...node, x: pos.x, y: pos.y } : node;
      }),
      edges: source.edges,
    };
  };

  const categoryByKind = (): Record<string, string> => {
    const map: Record<string, string> = {};
    for (const item of props.palette) {
      map[item.kind] = item.category;
    }
    return map;
  };

  const connectedInputsByNode = (): Record<string, Set<string>> => {
    const map: Record<string, Set<string>> = {};
    for (const edge of effectiveGraph().edges) {
      let set = map[edge.toNode];
      if (!set) {
        set = new Set<string>();
        map[edge.toNode] = set;
      }
      set.add(edge.toPort);
    }
    return map;
  };

  const clearRejectionSoon = (message: string) => {
    rejectionNotice.set(message);
  };

  const emitPositions = (graph: NodeGraph) => {
    const positions: Record<string, { x: number; y: number }> = {};
    for (const node of graph.nodes) {
      positions[node.id] = { x: node.x, y: node.y };
    }
    props.onLayoutChange?.(positions);
  };

  const openPaletteAt = (screenPos: Point2D) => {
    if (props.readOnly) {
      return;
    }
    const size = viewportSize();
    const clampedX = Math.max(12, Math.min(Math.max(12, size.width - 276), screenPos.x));
    const clampedY = Math.max(12, Math.min(Math.max(12, size.height - 280), screenPos.y));
    paletteScreenPos.set({ x: clampedX, y: clampedY });
    paletteGraphPos.set(screenToGraph(screenPos, viewport()));
    paletteOpen.set(true);
  };

  const addNodeFromPalette = (item: NodePaletteItem) => {
    if (props.readOnly) {
      return;
    }
    const current = effectiveGraph();
    const id = nextUniqueId(
      item.kind,
      current.nodes.map((n) => n.id),
    );
    const pos = paletteGraphPos();
    const newNode: GraphNode = {
      id,
      kind: item.kind,
      title: item.label,
      x: Math.round(pos.x),
      y: Math.round(pos.y),
      data: item.defaultData ? { ...item.defaultData } : undefined,
      ports: item.defaultPorts.map((p) => ({
        ...p,
        enumValues: p.enumValues ? [...p.enumValues] : undefined,
      })),
    };
    const nextGraph: NodeGraph = {
      nodes: [...current.nodes, newNode],
      edges: [...current.edges],
    };
    paletteOpen.set(false);
    selectedNodeId.set(id);
    selectedEdgeId.set(null);
    rejectionNotice.set(null);
    props.onChange?.(nextGraph);
  };

  const deleteNode = (nodeId: string) => {
    if (props.readOnly) {
      return;
    }
    const current = effectiveGraph();
    const nextGraph: NodeGraph = {
      nodes: current.nodes.filter((n) => n.id !== nodeId),
      edges: current.edges.filter((e) => e.fromNode !== nodeId && e.toNode !== nodeId),
    };
    if (selectedNodeId() === nodeId) {
      selectedNodeId.set(null);
    }
    if (connectSource()?.nodeId === nodeId) {
      connectSource.set(null);
    }
    const nextLocal = { ...localPositions() };
    delete nextLocal[nodeId];
    localPositions.set(nextLocal);
    rejectionNotice.set(null);
    props.onChange?.(nextGraph);
  };

  const deleteEdge = (edgeId: string) => {
    if (props.readOnly) {
      return;
    }
    const current = effectiveGraph();
    const nextGraph: NodeGraph = {
      nodes: [...current.nodes],
      edges: current.edges.filter((e) => e.id !== edgeId),
    };
    if (selectedEdgeId() === edgeId) {
      selectedEdgeId.set(null);
    }
    rejectionNotice.set(null);
    props.onChange?.(nextGraph);
  };

  const commitConnection = (
    fromNode: string,
    fromPort: string,
    toNode: string,
    toPort: string,
  ): boolean => {
    if (props.readOnly) {
      return false;
    }
    const current = effectiveGraph();
    const check = canConnectPorts(current, fromNode, fromPort, toNode, toPort);
    if (!check.ok) {
      const msg =
        check.reason === "cycle"
          ? "Cannot connect: cycles are not allowed"
          : check.reason === "type-mismatch"
            ? "Cannot connect: incompatible port types"
            : check.reason === "duplicate"
              ? "Ports are already connected"
              : "Invalid port connection";
      clearRejectionSoon(msg);
      return false;
    }
    // Single incoming wire per input port: replace any existing wire targeting (toNode, toPort).
    const filteredEdges = current.edges.filter(
      (e) => !(e.toNode === toNode && e.toPort === toPort),
    );
    const id = nextUniqueId(
      "edge",
      filteredEdges.map((e) => e.id),
    );
    const nextEdge: GraphEdge = {
      id,
      fromNode,
      fromPort,
      toNode,
      toPort,
    };
    const nextGraph: NodeGraph = {
      nodes: [...current.nodes],
      edges: [...filteredEdges, nextEdge],
    };
    selectedEdgeId.set(id);
    selectedNodeId.set(null);
    connectSource.set(null);
    rejectionNotice.set(null);
    props.onChange?.(nextGraph);
    return true;
  };

  const handlePortPress = (nodeId: string, port: NodePortDef) => {
    if (props.readOnly) {
      return;
    }
    if (port.direction === "out") {
      const existing = connectSource();
      if (existing && existing.nodeId === nodeId && existing.portId === port.id) {
        connectSource.set(null);
      } else {
        connectSource.set({ nodeId, portId: port.id });
        rejectionNotice.set(null);
      }
      return;
    }
    // Input port pressed: if an output source is armed, connect them.
    const source = connectSource();
    if (source) {
      commitConnection(source.nodeId, source.portId, nodeId, port.id);
    }
  };

  const findSnapInputPort = (
    graphPt: Point2D,
    fromNode: string,
    fromPort: string,
  ): PendingWire["target"] => {
    const graph = effectiveGraph();
    let best: {
      nodeId: string;
      portId: string;
      dist: number;
      check: ConnectionCheck;
    } | null = null;
    for (const node of graph.nodes) {
      for (const port of node.ports) {
        if (port.direction !== "in") {
          continue;
        }
        const anchor = getPortPosition(node, port.id);
        if (!anchor) {
          continue;
        }
        const dx = anchor.x - graphPt.x;
        const dy = anchor.y - graphPt.y;
        const dist = Math.hypot(dx, dy);
        if (dist <= SNAP_RADIUS_GRAPH && (!best || dist < best.dist)) {
          best = {
            nodeId: node.id,
            portId: port.id,
            dist,
            check: canConnectPorts(graph, fromNode, fromPort, node.id, port.id),
          };
        }
      }
    }
    if (!best) {
      return null;
    }
    return {
      nodeId: best.nodeId,
      portId: best.portId,
      valid: best.check.ok,
      reason: best.check.ok ? undefined : best.check.reason,
    };
  };

  const pageToGraph = (pageX: number, pageY: number): Point2D => {
    const origin = rootOrigin();
    return screenToGraph({ x: pageX - origin.x, y: pageY - origin.y }, viewport());
  };

  const handlePortWireStart = (
    nodeId: string,
    port: NodePortDef,
    pageX: number,
    pageY: number,
  ) => {
    if (props.readOnly || port.direction !== "out") {
      return;
    }
    const node = effectiveGraph().nodes.find((n) => n.id === nodeId);
    const start = node ? getPortPosition(node, port.id) : null;
    if (!start) {
      return;
    }
    activeWireSource = { nodeId, port };
    const current = pageToGraph(pageX, pageY);
    pendingWire.set({
      fromNode: nodeId,
      fromPort: port.id,
      fromType: port.type,
      start,
      current,
      target: findSnapInputPort(current, nodeId, port.id),
    });
    rejectionNotice.set(null);
  };

  const handlePortWireMove = (pageX: number, pageY: number) => {
    const src = activeWireSource;
    const prev = pendingWire();
    if (!src || !prev) {
      return;
    }
    const current = pageToGraph(pageX, pageY);
    const target = findSnapInputPort(current, src.nodeId, src.port.id);
    pendingWire.set({
      ...prev,
      current,
      target,
    });
  };

  const handlePortWireEnd = (pageX: number, pageY: number) => {
    const src = activeWireSource;
    const prev = pendingWire();
    activeWireSource = null;
    pendingWire.set(null);
    if (!src || !prev) {
      return;
    }
    const releasePt = pageToGraph(pageX, pageY);
    const target = findSnapInputPort(releasePt, src.nodeId, src.port.id) ?? prev.target;
    if (target) {
      commitConnection(src.nodeId, src.port.id, target.nodeId, target.portId);
    }
  };

  const handleNodeDragStart = (nodeId: string, pageX: number, pageY: number) => {
    const node = effectiveGraph().nodes.find((n) => n.id === nodeId);
    if (!node) {
      return;
    }
    activeNodeDrag = {
      nodeId,
      startPageX: pageX,
      startPageY: pageY,
      originX: node.x,
      originY: node.y,
      moved: false,
    };
  };

  const handleNodeDragMove = (nodeId: string, pageX: number, pageY: number) => {
    if (!activeNodeDrag || activeNodeDrag.nodeId !== nodeId) {
      return;
    }
    const z = clampZoom(viewport().zoom);
    const dx = (pageX - activeNodeDrag.startPageX) / z;
    const dy = (pageY - activeNodeDrag.startPageY) / z;
    if (Math.abs(dx) > 1 || Math.abs(dy) > 1) {
      activeNodeDrag.moved = true;
    }
    const nextX = Math.round(activeNodeDrag.originX + dx);
    const nextY = Math.round(activeNodeDrag.originY + dy);
    localPositions.set({
      ...localPositions(),
      [nodeId]: { x: nextX, y: nextY },
    });
  };

  const handleNodeDragEnd = (nodeId: string, pageX: number, pageY: number) => {
    if (!activeNodeDrag || activeNodeDrag.nodeId !== nodeId) {
      return;
    }
    handleNodeDragMove(nodeId, pageX, pageY);
    const moved = activeNodeDrag.moved;
    activeNodeDrag = null;
    if (!moved) {
      return;
    }
    const updatedGraph = effectiveGraph();
    if (props.onLayoutChange) {
      emitPositions(updatedGraph);
    } else {
      props.onChange?.(updatedGraph);
    }
  };

  const handlePortValueChange = (nodeId: string, portId: string, value: unknown) => {
    if (props.readOnly) {
      return;
    }
    const current = effectiveGraph();
    const nextGraph: NodeGraph = {
      nodes: current.nodes.map((node) =>
        node.id === nodeId
          ? {
              ...node,
              data: {
                ...(node.data ?? {}),
                [portId]: value,
              },
            }
          : node,
      ),
      edges: [...current.edges],
    };
    props.onChange?.(nextGraph);
  };

  const handleWheel = (e: WheelEvent) => {
    const scale = e.deltaMode === "lines" ? 24 : 1;
    const dx = e.delta.x * scale;
    const dy = e.delta.y * scale;
    const vp = viewport();
    if (e.modifiers.platform || e.modifiers.control) {
      const factor = Math.exp(-dy * 0.0025);
      viewport.set(zoomViewportAt(vp, vp.zoom * factor, e.position));
    } else {
      viewport.set({
        ...vp,
        panX: vp.panX - dx,
        panY: vp.panY - dy,
      });
    }
  };

  const handleCanvasPress = (e: PressEvent) => {
    if (e.clickCount >= 2 && !props.readOnly) {
      openPaletteAt(e.position);
      return;
    }
    paletteOpen.set(false);
    connectSource.set(null);
    rejectionNotice.set(null);

    // Hit-test wires on empty canvas click.
    const graphPt = screenToGraph(e.position, viewport());
    const threshold = 10 / clampZoom(viewport().zoom);
    const current = effectiveGraph();
    const nodeMap = new Map(current.nodes.map((n) => [n.id, n]));
    let hitEdge: string | null = null;
    let bestDist = threshold;
    for (const edge of current.edges) {
      const fromNode = nodeMap.get(edge.fromNode);
      const toNode = nodeMap.get(edge.toNode);
      if (!fromNode || !toNode) continue;
      const start = getPortPosition(fromNode, edge.fromPort);
      const end = getPortPosition(toNode, edge.toPort);
      if (!start || !end) continue;
      const d = distanceToBezier(graphPt, start, end);
      if (d <= bestDist) {
        bestDist = d;
        hitEdge = edge.id;
      }
    }
    if (hitEdge) {
      selectedEdgeId.set(hitEdge);
      selectedNodeId.set(null);
    } else {
      selectedNodeId.set(null);
      selectedEdgeId.set(null);
    }
  };

  const handleContextMenu = (e: ContextMenuEvent) => {
    if (!props.readOnly) {
      openPaletteAt(e.position);
    }
  };

  const handlePanGrant = (e: GestureResponderEvent) => {
    const vp = viewport();
    activePanDrag = {
      startPageX: e.pageX,
      startPageY: e.pageY,
      originPanX: vp.panX,
      originPanY: vp.panY,
    };
  };

  const handlePanMove = (e: GestureResponderEvent) => {
    if (!activePanDrag) {
      return;
    }
    const dx = e.pageX - activePanDrag.startPageX;
    const dy = e.pageY - activePanDrag.startPageY;
    viewport.set({
      ...viewport(),
      panX: Math.round(activePanDrag.originPanX + dx),
      panY: Math.round(activePanDrag.originPanY + dy),
    });
  };

  const handlePanRelease = () => {
    activePanDrag = null;
  };

  const handleKeyDown = (e: KeyEvent) => {
    if (e.key === " " || e.code === "Space") {
      spaceHeld.set(true);
      return;
    }
    if (e.key === "Escape") {
      paletteOpen.set(false);
      connectSource.set(null);
      pendingWire.set(null);
      rejectionNotice.set(null);
      return;
    }
    if ((e.key === "Delete" || e.key === "Backspace") && !props.readOnly) {
      const nodeId = selectedNodeId();
      if (nodeId) {
        deleteNode(nodeId);
        return;
      }
      const edgeId = selectedEdgeId();
      if (edgeId) {
        deleteEdge(edgeId);
      }
    }
  };

  const handleKeyUp = (e: KeyEvent) => {
    if (e.key === " " || e.code === "Space") {
      spaceHeld.set(false);
    }
  };

  const handleFit = () => {
    viewport.set(computeFitViewport(effectiveGraph(), viewportSize()));
  };

  const handleResetZoom = () => {
    viewport.set({ panX: 0, panY: 0, zoom: 1 });
  };

  const handleAutoLayout = () => {
    if (props.readOnly) {
      return;
    }
    const laidOut = autoLayoutGraph(effectiveGraph());
    const nextPositions: Record<string, Point2D> = {};
    for (const node of laidOut.nodes) {
      nextPositions[node.id] = { x: node.x, y: node.y };
    }
    localPositions.set(nextPositions);
    emitPositions(laidOut);
    if (!props.onLayoutChange) {
      props.onChange?.(laidOut);
    }
    viewport.set(computeFitViewport(laidOut, viewportSize()));
  };

  const zoomPercent = () => `${Math.round(viewport().zoom * 100)}%`;

  const compatibilityForNode = (node: GraphNode): Record<string, ConnectionCheck> => {
    const wire = pendingWire();
    const armed = connectSource();
    const srcNode = wire?.fromNode ?? armed?.nodeId ?? null;
    const srcPort = wire?.fromPort ?? armed?.portId ?? null;
    if (!srcNode || !srcPort) {
      return {};
    }
    const graph = effectiveGraph();
    const result: Record<string, ConnectionCheck> = {};
    for (const port of node.ports) {
      if (port.direction === "in") {
        result[port.id] = canConnectPorts(graph, srcNode, srcPort, node.id, port.id);
      }
    }
    return result;
  };

  return (
    <View
      testID="node-editor"
      accessibilityLabel="Node editor canvas"
      focusable
      onLayout={(e) => {
        const size = {
          width: e.bounds.size.width,
          height: e.bounds.size.height,
        };
        viewportSize.set(size);
        rootOrigin.set({ x: e.bounds.origin.x, y: e.bounds.origin.y });
        if (!didInitialFit && size.width > 0 && size.height > 0) {
          const graph = effectiveGraph();
          if (graph.nodes.length > 0) {
            didInitialFit = true;
            viewport.set(computeFitViewport(graph, size));
          }
        }
      }}
      onWheel={handleWheel}
      onKeyDown={handleKeyDown}
      onKeyUp={handleKeyUp}
      class="flex-1 relative overflow-hidden bg-(--tinto.nodeeditor.canvas.bg)"
      style={{ cursor: spaceHeld() ? "grab" : "default" }}
    >
      {/* Background interaction surface for pan, click-deselect, double-click, and right-click */}
      <View
        testID="node-editor-surface"
        class="absolute inset-0"
        onPress={handleCanvasPress}
        onContextMenu={handleContextMenu}
        onStartShouldSetResponder={() => true}
        onResponderGrant={handlePanGrant}
        onResponderMove={handlePanMove}
        onResponderRelease={handlePanRelease}
        onResponderTerminate={handlePanRelease}
      />

      {/* Dot grid + Bezier wires + live preview badges */}
      <WireLayer
        graph={effectiveGraph()}
        viewport={viewport()}
        selectedEdgeId={selectedEdgeId()}
        pendingWire={pendingWire()}
        readOnly={props.readOnly}
        onSelectEdge={(edgeId) => {
          selectedEdgeId.set(edgeId);
          selectedNodeId.set(null);
        }}
        onDeleteEdge={deleteEdge}
      />

      {/* World-space transformed node cards */}
      <View
        class="absolute inset-0"
        style={{
          pointerEvents: "box-none",
          transformOrigin: "top left",
          transform: [
            { translateX: viewport().panX },
            { translateY: viewport().panY },
            { scale: viewport().zoom },
          ],
        }}
      >
        <Each of={effectiveGraph().nodes} key={(node) => node.id}>
          {(node) => {
            const connectedSet = () =>
              connectedInputsByNode()[node().id] ?? new Set<string>();
            const activeSourcePort = () => {
              const w = pendingWire();
              if (w && w.fromNode === node().id) return w.fromPort;
              const s = connectSource();
              if (s && s.nodeId === node().id) return s.portId;
              return null;
            };
            return (
              <NodeCard
                node={node()}
                category={categoryByKind()[node().kind]}
                selected={selectedNodeId() === node().id}
                readOnly={props.readOnly}
                connectedInputPortIds={connectedSet()}
                pendingWire={pendingWire()}
                pendingCompatibility={compatibilityForNode(node())}
                activeSourcePortId={activeSourcePort()}
                onSelect={(id) => {
                  selectedNodeId.set(id);
                  selectedEdgeId.set(null);
                }}
                onDelete={deleteNode}
                onDragStart={handleNodeDragStart}
                onDragMove={handleNodeDragMove}
                onDragEnd={handleNodeDragEnd}
                onPortWireStart={handlePortWireStart}
                onPortWireMove={handlePortWireMove}
                onPortWireEnd={handlePortWireEnd}
                onPortPress={handlePortPress}
                onPortValueChange={handlePortValueChange}
              />
            );
          }}
        </Each>
      </View>

      {/* Floating top-left toolbar */}
      <View
        testID="node-editor-toolbar"
        style={{ position: "absolute", left: 12, top: 12, zIndex: 30 }}
        class="flex-row items-center gap-1 p-1 rounded-(--tinto.nodeeditor.radius) bg-(--tinto.nodeeditor.overlay.bg) border border-(--tinto.nodeeditor.overlay.border)"
      >
        <If when={!props.readOnly}>
          <Button
            testID="node-editor-add"
            text="+ Add Node"
            size="small"
            variant="primary"
            onPress={() => {
              if (paletteOpen()) {
                paletteOpen.set(false);
              } else {
                openPaletteAt({ x: 16, y: 54 });
              }
            }}
          />
        </If>

        <Button
          testID="node-editor-fit"
          text="Fit"
          size="small"
          variant="ghost"
          onPress={handleFit}
        />

        <Button
          testID="node-editor-reset-zoom"
          text={zoomPercent()}
          size="small"
          variant="ghost"
          onPress={handleResetZoom}
        />

        <If when={!props.readOnly}>
          <Button
            testID="node-editor-auto-layout"
            text="Layout"
            size="small"
            variant="ghost"
            onPress={handleAutoLayout}
          />
        </If>

        <If
          when={
            !props.readOnly && (selectedNodeId() !== null || selectedEdgeId() !== null)
          }
        >
          <Button
            testID="node-editor-delete-selected"
            text="Delete"
            size="small"
            variant="danger"
            onPress={() => {
              const nid = selectedNodeId();
              if (nid) {
                deleteNode(nid);
                return;
              }
              const eid = selectedEdgeId();
              if (eid) {
                deleteEdge(eid);
              }
            }}
          />
        </If>
      </View>

      {/* Connection feedback / rejection toast */}
      <If when={Boolean(rejectionNotice())}>
        <View
          testID="node-editor-notice"
          style={{ position: "absolute", right: 12, top: 12, zIndex: 35 }}
          class="px-3 py-1 rounded-(--tinto.nodeeditor.radius-small) bg-(--tinto.nodeeditor.danger.bg) border border-(--tinto.nodeeditor.wire.danger)"
        >
          <Text class="text-(--tinto.nodeeditor.danger.text) text-xs">
            {rejectionNotice() ?? ""}
          </Text>
        </View>
      </If>

      {/* Empty graph hint */}
      <If when={effectiveGraph().nodes.length === 0}>
        <View
          testID="node-editor-empty"
          class="absolute inset-0 items-center justify-center"
          style={{ pointerEvents: "none" }}
        >
          <View class="px-4 py-3 rounded-(--tinto.nodeeditor.radius) bg-(--tinto.nodeeditor.node.bg) border border-(--tinto.nodeeditor.node.border-muted) items-center gap-1">
            <Text class="text-(--tinto.nodeeditor.text) text-xs font-semibold">Empty Graph</Text>
            <Text class="text-(--tinto.nodeeditor.text-muted) text-xs">
              {props.readOnly
                ? "No nodes to display."
                : "Click + Add Node or double-click the canvas to add a node."}
            </Text>
          </View>
        </View>
      </If>

      {/* Floating searchable node palette */}
      <NodePalette
        open={paletteOpen()}
        palette={props.palette}
        position={paletteScreenPos()}
        onSelect={addNodeFromPalette}
        onClose={() => paletteOpen.set(false)}
      />
    </View>
  );
}
