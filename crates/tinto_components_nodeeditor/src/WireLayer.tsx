// Background dot grid, cubic Bezier wire rendering, and midpoint live-preview badges
// for `tinto_components_nodeeditor`. Styled from active theme tokens with neutral fallbacks.

import { Canvas, Text, token, View, type CanvasRenderingContext2D } from "nsh";
import {
  computeBezierPoints,
  getPortPosition,
  graphToScreen,
} from "./layout";
import {
  PORT_TYPE_VISUALS,
  type GraphEdge,
  type GraphNode,
  type NodeGraph,
  type PendingWire,
  type Point2D,
  type ViewportState,
} from "./types";

export interface WireLayerProps {
  graph: NodeGraph;
  viewport: ViewportState;
  selectedEdgeId: string | null;
  pendingWire: PendingWire | null;
  readOnly?: boolean;
  onSelectEdge: (edgeId: string) => void;
  onDeleteEdge?: (edgeId: string) => void;
}

interface ResolvedEdge {
  edge: GraphEdge;
  start: Point2D;
  end: Point2D;
  midpoint: Point2D;
  colorRole: keyof typeof PORT_TYPE_VISUALS extends never ? string : string;
}

const FALLBACK_COLORS: Record<string, string> = {
  "surface-border-muted": "rgb(113, 113, 122)",
  "interaction-focus-ring": "rgb(59, 130, 246)",
  "intent-danger-accent": "rgb(239, 68, 68)",
  "intent-success-accent": "rgb(34, 197, 94)",
  "intent-primary-accent": "rgb(59, 130, 246)",
  "intent-alerts-warning-accent": "rgb(245, 158, 11)",
  "intent-alerts-info-accent": "rgb(14, 165, 233)",
  "intent-alerts-success-accent": "rgb(16, 185, 129)",
  "intent-neutral-accent": "rgb(148, 163, 184)",
};

function resolveColorToken(name: string): string {
  const value: unknown = token(name as never);
  if (typeof value === "string" && value.length > 0) {
    return value;
  }
  return FALLBACK_COLORS[name] ?? "rgb(148, 163, 184)";
}

function drawDotGrid(
  cx: CanvasRenderingContext2D,
  width: number,
  height: number,
  viewport: ViewportState,
): void {
  const step = 24 * viewport.zoom;
  if (step < 8 || width <= 0 || height <= 0) {
    return;
  }
  const offsetX = ((viewport.panX % step) + step) % step;
  const offsetY = ((viewport.panY % step) + step) % step;
  cx.fillStyle = resolveColorToken("surface-border-muted");
  cx.globalAlpha = 0.65;
  const radius = Math.max(0.8, Math.min(1.8, viewport.zoom * 1.15));
  for (let x = offsetX; x < width; x += step) {
    for (let y = offsetY; y < height; y += step) {
      cx.beginPath();
      cx.arc(x, y, radius, 0, Math.PI * 2);
      cx.fill();
    }
  }
  cx.globalAlpha = 1;
}

function drawCubicWire(
  cx: CanvasRenderingContext2D,
  start: Point2D,
  end: Point2D,
  color: string,
  lineWidth: number,
  dashed: boolean,
  selected: boolean,
): void {
  const curve = computeBezierPoints(start, end);
  cx.save();
  cx.lineCap = "round";
  cx.lineJoin = "round";
  if (dashed) {
    cx.setLineDash([6, 4]);
  }
  if (selected) {
    cx.beginPath();
    cx.moveTo(curve.start.x, curve.start.y);
    cx.bezierCurveTo(
      curve.cp1.x,
      curve.cp1.y,
      curve.cp2.x,
      curve.cp2.y,
      curve.end.x,
      curve.end.y,
    );
    cx.strokeStyle = resolveColorToken("interaction-focus-ring");
    cx.globalAlpha = 0.28;
    cx.lineWidth = lineWidth + 5;
    cx.stroke();
    cx.globalAlpha = 1;
  }
  cx.beginPath();
  cx.moveTo(curve.start.x, curve.start.y);
  cx.bezierCurveTo(
    curve.cp1.x,
    curve.cp1.y,
    curve.cp2.x,
    curve.cp2.y,
    curve.end.x,
    curve.end.y,
  );
  cx.strokeStyle = color;
  cx.lineWidth = lineWidth;
  cx.stroke();
  cx.restore();
}

export function WireLayer(props: WireLayerProps) {
  const resolvedEdges = (): ResolvedEdge[] => {
    const nodeMap = new Map<string, GraphNode>();
    for (const node of props.graph.nodes) {
      nodeMap.set(node.id, node);
    }
    const items: ResolvedEdge[] = [];
    for (const edge of props.graph.edges) {
      const fromNode = nodeMap.get(edge.fromNode);
      const toNode = nodeMap.get(edge.toNode);
      if (!fromNode || !toNode) {
        continue;
      }
      const fromGraph = getPortPosition(fromNode, edge.fromPort);
      const toGraph = getPortPosition(toNode, edge.toPort);
      if (!fromGraph || !toGraph) {
        continue;
      }
      const start = graphToScreen(fromGraph, props.viewport);
      const end = graphToScreen(toGraph, props.viewport);
      const curve = computeBezierPoints(start, end);
      const fromPort = fromNode.ports.find((p) => p.id === edge.fromPort);
      const portTheme = PORT_TYPE_VISUALS[fromPort?.type ?? "any"];
      items.push({
        edge,
        start,
        end,
        midpoint: curve.midpoint,
        colorRole: portTheme.roleName,
      });
    }
    return items;
  };

  return (
    <View class="absolute inset-0" style={{ pointerEvents: "box-none" }}>
      <Canvas
        testID="node-editor-wire-canvas"
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx, size) => {
          cx.clearRect(0, 0, size.width, size.height);
          drawDotGrid(cx, size.width, size.height, props.viewport);

          const edges = resolvedEdges();
          for (const item of edges) {
            const isSelected = props.selectedEdgeId === item.edge.id;
            const strokeColor = isSelected
              ? resolveColorToken("interaction-focus-ring")
              : resolveColorToken(item.colorRole);
            drawCubicWire(
              cx,
              item.start,
              item.end,
              strokeColor,
              isSelected ? 3 : 2.25,
              false,
              isSelected,
            );
          }

          const pending = props.pendingWire;
          if (pending) {
            const start = graphToScreen(pending.start, props.viewport);
            const end = graphToScreen(pending.current, props.viewport);
            const rejected = pending.target !== null && !pending.target.valid;
            const snapped = pending.target !== null && pending.target.valid;
            const color = rejected
              ? resolveColorToken("intent-danger-accent")
              : snapped
                ? resolveColorToken("interaction-focus-ring")
                : resolveColorToken(PORT_TYPE_VISUALS[pending.fromType].roleName);
            drawCubicWire(cx, start, end, color, snapped ? 3 : 2.25, !snapped, snapped);
          }
        }}
      />

      <View class="absolute inset-0" style={{ pointerEvents: "box-none" }}>
        <Each of={resolvedEdges()} key={(item) => item.edge.id}>
          {(item) => {
            const isSelected = () => props.selectedEdgeId === item().edge.id;
            const hasPreview = () =>
              typeof item().edge.livePreview === "string" &&
              item().edge.livePreview!.length > 0;
            return (
              <View
                style={{
                  position: "absolute",
                  left: Math.round(item().midpoint.x - (hasPreview() ? 44 : 10)),
                  top: Math.round(item().midpoint.y - 11),
                  pointerEvents: "box-none",
                }}
                class="flex-row items-center gap-gap1"
              >
                <View
                  testID={`node-edge-${item().edge.id}`}
                  role="button"
                  accessibilityLabel={
                    hasPreview()
                      ? `Wire ${item().edge.id}: ${item().edge.livePreview}`
                      : `Wire ${item().edge.id}`
                  }
                  accessibilityState={{ selected: isSelected() }}
                  onPress={() => props.onSelectEdge(item().edge.id)}
                  class={
                    hasPreview()
                      ? `px-inset2 py-0.5 rounded-small border ${
                          isSelected()
                            ? "bg-intent-primary-bg-translucent border-interaction-focus-ring"
                            : "bg-surface-overlay border-surface-border hover:bg-intent-neutral-bg-hover"
                        }`
                      : `w-5 h-5 rounded-full items-center justify-center border ${
                          isSelected()
                            ? "bg-intent-primary-bg border-interaction-focus-ring"
                            : "bg-surface-overlay border-surface-border-muted opacity-75 hover:opacity-100"
                        }`
                  }
                  style={{ cursor: "pointer" }}
                >
                  <If
                    when={hasPreview()}
                    else={
                      <View
                        class={`w-1.5 h-1.5 rounded-full ${
                          isSelected() ? "bg-intent-primary-text" : "bg-surface-text-muted"
                        }`}
                      />
                    }
                  >
                    <Text
                      testID={`node-edge-preview-${item().edge.id}`}
                      class="text-surface-text text-small-code line-clamp-1"
                    >
                      {item().edge.livePreview ?? ""}
                    </Text>
                  </If>
                </View>

                <If when={isSelected() && !props.readOnly && Boolean(props.onDeleteEdge)}>
                  <View
                    testID={`node-edge-delete-${item().edge.id}`}
                    role="button"
                    accessibilityLabel={`Disconnect ${item().edge.id}`}
                    onPress={() => props.onDeleteEdge?.(item().edge.id)}
                    class="w-5 h-5 rounded-full items-center justify-center bg-intent-danger-bg border border-surface-border"
                    style={{ cursor: "pointer" }}
                  >
                    <Text class="text-intent-danger-text text-small-regular">×</Text>
                  </View>
                </If>
              </View>
            );
          }}
        </Each>
      </View>
    </View>
  );
}
