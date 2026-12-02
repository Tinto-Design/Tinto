// Headless test host app for `NodeEditor.test.tsx`.
import { mount, signal, Text, View } from "nsh";
import {
  NodeEditor,
  type NodeGraph,
  type NodePaletteItem,
} from "tinto_components_nodeeditor";

const INITIAL_GRAPH: NodeGraph = {
  nodes: [
    {
      id: "n-a",
      kind: "prop",
      title: "Alpha",
      x: 40,
      y: 80,
      ports: [
        { id: "out", label: "Number Out", type: "number", direction: "out" },
        { id: "in", label: "Back In", type: "number", direction: "in", defaultValue: 1 },
      ],
    },
    {
      id: "n-b",
      kind: "math",
      title: "Beta",
      x: 360,
      y: 80,
      data: { factor: 2 },
      ports: [
        { id: "out", label: "Result", type: "number", direction: "out" },
        { id: "value", label: "Input", type: "number", direction: "in" },
        { id: "factor", label: "Factor", type: "number", direction: "in", defaultValue: 2 },
      ],
    },
    {
      id: "n-c",
      kind: "literal",
      title: "Gamma",
      x: 360,
      y: 260,
      data: { flag: false },
      ports: [
        { id: "out", label: "Text", type: "string", direction: "out" },
        { id: "flag", label: "Flag", type: "boolean", direction: "in", defaultValue: false },
      ],
    },
  ],
  edges: [
    {
      id: "e-ab",
      fromNode: "n-a",
      fromPort: "out",
      toNode: "n-b",
      toPort: "value",
      livePreview: "42",
    },
  ],
};

const PALETTE: NodePaletteItem[] = [
  {
    kind: "compare",
    category: "Logic",
    label: "Compare",
    description: "Compares two numeric values.",
    defaultPorts: [
      { id: "result", label: "Matches", type: "boolean", direction: "out" },
      { id: "left", label: "Left", type: "number", direction: "in" },
      { id: "right", label: "Right", type: "number", direction: "in", defaultValue: 10 },
    ],
  },
  {
    kind: "template",
    category: "Text",
    label: "Template",
    description: "Formats text.",
    defaultPorts: [
      { id: "out", label: "Text", type: "string", direction: "out" },
      { id: "prefix", label: "Prefix", type: "string", direction: "in", defaultValue: "Hi" },
    ],
  },
];

const graph = signal<NodeGraph>(INITIAL_GRAPH);
const readOnly = signal(false);
const layoutLog = signal("layout:none");

function Harness() {
  const summary = () => {
    const g = graph();
    const nIds = g.nodes.map((n) => n.id).join(",");
    const eIds = g.edges.map((e) => `${e.fromNode}.${e.fromPort}->${e.toNode}.${e.toPort}`).join(",");
    const gammaFlag = g.nodes.find((n) => n.id === "n-c")?.data?.flag;
    return `nodes:${g.nodes.length}|edges:${g.edges.length}|n:${nIds}|e:${eIds}|flag:${String(gammaFlag)}`;
  };

  return (
    <View class="flex-1 bg-surface-app">
      <View class="flex-row items-center gap-gap2 px-inset2 py-inset1 bg-surface-panel1 border-b border-surface-border-muted">
        <Text testID="harness-summary" class="text-surface-text text-small-code">
          {summary()}
        </Text>
        <Text testID="harness-layout" class="text-surface-text-muted text-small-code">
          {layoutLog()}
        </Text>
        <View
          testID="harness-toggle-readonly"
          role="button"
          onPress={() => readOnly.set(!readOnly())}
          class="px-inset2 py-0.5 rounded-small bg-intent-neutral-bg"
        >
          <Text class="text-intent-neutral-text text-small-regular">Toggle ReadOnly</Text>
        </View>
      </View>
      <NodeEditor
        graph={graph()}
        palette={PALETTE}
        readOnly={readOnly()}
        onChange={(next) => graph.set(next)}
        onLayoutChange={(positions) => {
          const a = positions["n-a"];
          layoutLog.set(a ? `layout:n-a=${Math.round(a.x)},${Math.round(a.y)}` : "layout:updated");
        }}
      />
    </View>
  );
}

mount(Harness);
