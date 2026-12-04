// Draggable node card with semantic accent stripe, color-coded input/output ports,
// and inline literal editors for unconnected input ports.

import { Text, View, type GestureResponderEvent } from "nsh";
import { Input } from "nsh/base";
import { Select } from "tinto/components";
import {
  NODE_BODY_PADDING_Y,
  NODE_HEADER_HEIGHT,
  NODE_PORT_ROW_HEIGHT,
  NODE_WIDTH,
  orderedNodePorts,
} from "./layout";
import {
  nodeAccentClass,
  PORT_TYPE_VISUALS,
  type ConnectionCheck,
  type GraphNode,
  type NodePortDef,
  type PendingWire,
} from "./types";

export interface NodeCardProps {
  node: GraphNode;
  category?: string;
  selected: boolean;
  readOnly?: boolean;
  connectedInputPortIds: ReadonlySet<string>;
  pendingWire: PendingWire | null;
  pendingCompatibility: Record<string, ConnectionCheck>;
  activeSourcePortId?: string | null;
  onSelect: (nodeId: string) => void;
  onDelete: (nodeId: string) => void;
  onDragStart: (nodeId: string, pageX: number, pageY: number) => void;
  onDragMove: (nodeId: string, pageX: number, pageY: number) => void;
  onDragEnd: (nodeId: string, pageX: number, pageY: number) => void;
  onPortWireStart: (nodeId: string, port: NodePortDef, pageX: number, pageY: number) => void;
  onPortWireMove: (pageX: number, pageY: number) => void;
  onPortWireEnd: (pageX: number, pageY: number) => void;
  onPortPress: (nodeId: string, port: NodePortDef) => void;
  onPortValueChange: (nodeId: string, portId: string, value: unknown) => void;
}

function readPortValue(node: GraphNode, port: NodePortDef): unknown {
  if (node.data && Object.prototype.hasOwnProperty.call(node.data, port.id)) {
    return node.data[port.id];
  }
  return port.defaultValue;
}

export function NodeCard(props: NodeCardProps) {
  const ports = () => orderedNodePorts(props.node);

  const handleHeaderGrant = (e: GestureResponderEvent) => {
    e.stopPropagation();
    props.onSelect(props.node.id);
    if (!props.readOnly) {
      props.onDragStart(props.node.id, e.pageX, e.pageY);
    }
  };

  const handleHeaderMove = (e: GestureResponderEvent) => {
    if (!props.readOnly) {
      props.onDragMove(props.node.id, e.pageX, e.pageY);
    }
  };

  const handleHeaderRelease = (e: GestureResponderEvent) => {
    if (!props.readOnly) {
      props.onDragEnd(props.node.id, e.pageX, e.pageY);
    }
  };

  return (
    <View
      testID={`node-card-${props.node.id}`}
      accessibilityLabel={props.node.title}
      accessibilityState={{ selected: props.selected }}
      style={{
        position: "absolute",
        left: props.node.x,
        top: props.node.y,
        width: NODE_WIDTH,
        zIndex: props.selected ? 20 : 10,
      }}
      class={`rounded-(--tinto.nodeeditor.radius) bg-(--tinto.nodeeditor.node.bg) border ${
        props.selected
          ? "border-(--tinto.nodeeditor.node.border-selected)"
          : "border-(--tinto.nodeeditor.node.border)"
      }`}
    >
      {/* Semantic accent stripe */}
      <View
        class={`h-1 w-full rounded-t-(--tinto.nodeeditor.radius) ${nodeAccentClass(props.node.kind, props.category)}`}
      />

      {/* Draggable header */}
      <View
        testID={`node-header-${props.node.id}`}
        role="button"
        accessibilityLabel={`${props.node.title} header`}
        style={{
          height: NODE_HEADER_HEIGHT - 4,
          cursor: props.readOnly ? "default" : "grab",
        }}
        class="flex-row items-center justify-between px-3 border-b border-(--tinto.nodeeditor.node.border-muted) bg-(--tinto.nodeeditor.node.header-bg)"
        onPress={() => props.onSelect(props.node.id)}
        onStartShouldSetResponder={() => true}
        onResponderGrant={handleHeaderGrant}
        onResponderMove={handleHeaderMove}
        onResponderRelease={handleHeaderRelease}
        onResponderTerminate={handleHeaderRelease}
      >
        <View class="flex-row items-center gap-2 flex-1">
          <Text class="text-(--tinto.nodeeditor.text) text-xs font-semibold line-clamp-1 flex-1">
            {props.node.title}
          </Text>
          <Text class="text-(--tinto.nodeeditor.text-subtle) text-xs">{props.node.kind}</Text>
        </View>
        <If when={!props.readOnly}>
          <View
            testID={`node-delete-${props.node.id}`}
            role="button"
            accessibilityLabel={`Delete ${props.node.title}`}
            onPress={() => props.onDelete(props.node.id)}
            class="w-5 h-5 ml-1 rounded-(--tinto.nodeeditor.radius-small) items-center justify-center hover:bg-(--tinto.nodeeditor.danger.bg-translucent)"
            style={{ cursor: "pointer" }}
          >
            <Text class="text-(--tinto.nodeeditor.text-muted) text-xs">×</Text>
          </View>
        </If>
      </View>

      {/* Ports body: outputs first (right edge), then inputs (left edge) */}
      <View
        style={{
          paddingTop: NODE_BODY_PADDING_Y,
          paddingBottom: NODE_BODY_PADDING_Y,
        }}
      >
        <Each of={ports().outputs} key={(port) => port.id}>
          {(port) => {
            const theme = () => PORT_TYPE_VISUALS[port().type];
            const isActiveSource = () => props.activeSourcePortId === port().id;
            return (
              <View
                style={{ height: NODE_PORT_ROW_HEIGHT }}
                class="flex-row items-center justify-end px-3 gap-2"
              >
                <Text class="text-(--tinto.nodeeditor.text-muted) text-xs line-clamp-1">
                  {port().label}
                </Text>
                <Text class={`font-mono text-xs ${theme().textClass}`}>{port().type}</Text>
                <View
                  testID={`node-port-${props.node.id}-${port().id}`}
                  role="button"
                  accessibilityLabel={`Output ${port().label} (${port().type})`}
                  accessibilityState={{ selected: isActiveSource() }}
                  onPress={() => {
                    if (!props.readOnly) {
                      props.onPortPress(props.node.id, port());
                    }
                  }}
                  onStartShouldSetResponder={() => !props.readOnly}
                  onResponderGrant={(e) => {
                    e.stopPropagation();
                    if (!props.readOnly) {
                      props.onPortWireStart(props.node.id, port(), e.pageX, e.pageY);
                    }
                  }}
                  onResponderMove={(e) => {
                    if (!props.readOnly) {
                      props.onPortWireMove(e.pageX, e.pageY);
                    }
                  }}
                  onResponderRelease={(e) => {
                    if (!props.readOnly) {
                      props.onPortWireEnd(e.pageX, e.pageY);
                    }
                  }}
                  onResponderTerminate={(e) => {
                    if (!props.readOnly) {
                      props.onPortWireEnd(e.pageX, e.pageY);
                    }
                  }}
                  style={{
                    position: "absolute",
                    right: -6,
                    cursor: props.readOnly ? "default" : "crosshair",
                  }}
                  class={`w-3 h-3 rounded-full border ${theme().dotBgClass} ${
                    isActiveSource()
                      ? "border-(--tinto.nodeeditor.node.border-selected)"
                      : theme().dotBorderClass
                  }`}
                />
              </View>
            );
          }}
        </Each>

        <Each of={ports().inputs} key={(port) => port.id}>
          {(port) => {
            const theme = () => PORT_TYPE_VISUALS[port().type];
            const connected = () => props.connectedInputPortIds.has(port().id);
            const compat = () => props.pendingCompatibility[port().id];
            const isTargeting = () =>
              props.pendingWire?.target?.nodeId === props.node.id &&
              props.pendingWire?.target?.portId === port().id;
            const isWireActive = () => props.pendingWire !== null;
            const isCompatibleTarget = () => isWireActive() && compat()?.ok === true;
            const isIncompatibleTarget = () => isWireActive() && compat()?.ok === false;
            const currentVal = () => readPortValue(props.node, port());

            return (
              <View
                style={{ height: NODE_PORT_ROW_HEIGHT }}
                class={`flex-row items-center px-3 gap-2 ${
                  isTargeting()
                    ? compat()?.ok
                      ? "bg-(--tinto.nodeeditor.drop-target.bg)"
                      : "bg-(--tinto.nodeeditor.danger.bg-translucent)"
                    : isCompatibleTarget()
                      ? "bg-(--tinto.nodeeditor.compatible.bg)"
                      : ""
                } ${isIncompatibleTarget() && !isTargeting() ? "opacity-50" : ""}`}
              >
                <View
                  testID={`node-port-${props.node.id}-${port().id}`}
                  role="button"
                  accessibilityLabel={`Input ${port().label} (${port().type})`}
                  onPress={() => {
                    if (!props.readOnly) {
                      props.onPortPress(props.node.id, port());
                    }
                  }}
                  style={{
                    position: "absolute",
                    left: -6,
                    cursor: props.readOnly ? "default" : "pointer",
                  }}
                  class={`w-3 h-3 rounded-full border ${
                    isTargeting() && compat()?.ok === false
                      ? "bg-(--tinto.nodeeditor.danger.bg) border-(--tinto.nodeeditor.wire.danger)"
                      : isCompatibleTarget()
                        ? "bg-(--tinto.nodeeditor.primary.bg) border-(--tinto.nodeeditor.node.border-selected)"
                        : `${theme().dotBgClass} ${theme().dotBorderClass}`
                  }`}
                />

                <Text class="text-(--tinto.nodeeditor.text) text-xs line-clamp-1">
                  {port().label}
                </Text>

                <If
                  when={!connected() && !props.readOnly}
                  else={
                    <View class="flex-1 items-end">
                      <Text class={`font-mono text-xs ${theme().textClass}`}>{port().type}</Text>
                    </View>
                  }
                >
                  <View class="flex-1 items-end">
                    <InlineLiteralEditor
                      nodeId={props.node.id}
                      port={port()}
                      value={currentVal()}
                      onChange={(nextVal) =>
                        props.onPortValueChange(props.node.id, port().id, nextVal)
                      }
                    />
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

function InlineLiteralEditor(props: {
  nodeId: string;
  port: NodePortDef;
  value: unknown;
  onChange: (next: unknown) => void;
}) {
  const testId = `node-input-${props.nodeId}-${props.port.id}`;

  if (props.port.type === "boolean") {
    const checked = () => Boolean(props.value);
    return (
      <View
        testID={testId}
        role="switch"
        accessibilityLabel={`${props.port.label} value`}
        accessibilityState={{ checked: checked() }}
        onPress={() => props.onChange(!checked())}
        class={`px-2 py-0.5 rounded-(--tinto.nodeeditor.radius-small) border ${
          checked()
            ? "bg-(--tinto.nodeeditor.primary.bg) border-(--tinto.nodeeditor.primary.border)"
            : "bg-(--tinto.nodeeditor.input.bg) border-(--tinto.nodeeditor.node.border-muted)"
        }`}
        style={{ cursor: "pointer" }}
      >
        <Text
          class={`font-mono text-xs ${
            checked() ? "text-(--tinto.nodeeditor.text-on-accent)" : "text-(--tinto.nodeeditor.text-muted)"
          }`}
        >
          {checked() ? "true" : "false"}
        </Text>
      </View>
    );
  }

  if (props.port.type === "enum" && props.port.enumValues && props.port.enumValues.length > 0) {
    const options = props.port.enumValues.map((v) => ({ value: v, label: v }));
    const selected = () =>
      typeof props.value === "string" ? props.value : props.port.enumValues?.[0] ?? null;
    return (
      <Select
        testID={testId}
        size="small"
        accessibilityLabel={`${props.port.label} option`}
        items={options}
        value={selected()}
        onChange={(e) => {
          if (e.value !== null) {
            props.onChange(e.value);
          }
        }}
      />
    );
  }

  if (props.port.type === "number") {
    const textVal = () =>
      typeof props.value === "number" && Number.isFinite(props.value)
        ? String(props.value)
        : props.value === undefined || props.value === null
          ? ""
          : String(props.value);
    return (
      <Input
        testID={testId}
        accessibilityLabel={`${props.port.label} number`}
        value={textVal()}
        placeholder="0"
        onChange={(e) => {
          const parsed = Number(e.value);
          props.onChange(e.value.trim() === "" || Number.isNaN(parsed) ? 0 : parsed);
        }}
        class="w-24 h-6 px-2 rounded-(--tinto.nodeeditor.radius-small) bg-(--tinto.nodeeditor.input.bg) border border-(--tinto.nodeeditor.node.border-muted) text-(--tinto.nodeeditor.text) font-mono text-xs"
      />
    );
  }

  const stringVal = () =>
    props.value === undefined || props.value === null ? "" : String(props.value);

  return (
    <Input
      testID={testId}
      accessibilityLabel={`${props.port.label} literal`}
      value={stringVal()}
      placeholder={props.port.type}
      onChange={(e) => props.onChange(e.value)}
      class="w-28 h-6 px-2 rounded-(--tinto.nodeeditor.radius-small) bg-(--tinto.nodeeditor.input.bg) border border-(--tinto.nodeeditor.node.border-muted) text-(--tinto.nodeeditor.text) text-xs"
    />
  );
}
