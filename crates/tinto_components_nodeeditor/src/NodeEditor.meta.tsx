// NodeEditor's Component Meta v2 previews: pure literal states rendered without arbitrary code.

import type { ComponentMeta } from "tinto/components";
import { NodeEditor } from "./NodeEditor";

export default {
  id: "node-editor",
  title: "NodeEditor",
  description:
    "Interactive visual node graph editor with zoomable dot-grid viewport, typed ports, Bezier wires with live value badges, cycle prevention, and searchable node palette.",
  group: "Editors",
  size: { width: 960, height: 540 },
  component: NodeEditor,
  sections: [
    {
      title: "Graphs",
      description:
        "Representative dataflow graphs covering empty, conditional logic, template composition, and read-only inspection states.",
      states: {
        Empty: {
          props: {
            graph: {
              nodes: [],
              edges: [],
            },
            palette: [
              {
                kind: "prop",
                category: "Inputs",
                label: "Input Value",
                description: "Reads a typed input value.",
                defaultPorts: [{ id: "value", label: "Value", type: "any", direction: "out" }],
              },
              {
                kind: "literal",
                category: "Inputs",
                label: "Text Literal",
                description: "Constant text value.",
                defaultPorts: [{ id: "value", label: "Text", type: "string", direction: "out" }],
                defaultData: { value: "Hello" },
              },
              {
                kind: "output",
                category: "Output",
                label: "Result",
                description: "Final graph output.",
                defaultPorts: [{ id: "value", label: "Value", type: "any", direction: "in" }],
              },
            ],
          },
        },
        SimpleCondition: {
          props: {
            graph: {
              nodes: [
                {
                  id: "n-count",
                  kind: "prop",
                  title: "itemCount",
                  x: 48,
                  y: 64,
                  ports: [{ id: "out", label: "Count", type: "number", direction: "out" }],
                },
                {
                  id: "n-compare",
                  kind: "compare",
                  title: "Greater Than",
                  x: 360,
                  y: 64,
                  data: { right: 0 },
                  ports: [
                    { id: "result", label: "Matches", type: "boolean", direction: "out" },
                    { id: "left", label: "Left", type: "number", direction: "in" },
                    { id: "right", label: "Right", type: "number", direction: "in", defaultValue: 0 },
                  ],
                },
                {
                  id: "n-out",
                  kind: "output",
                  title: "Visible",
                  x: 672,
                  y: 78,
                  ports: [{ id: "value", label: "Value", type: "boolean", direction: "in" }],
                },
              ],
              edges: [
                {
                  id: "e-count-left",
                  fromNode: "n-count",
                  fromPort: "out",
                  toNode: "n-compare",
                  toPort: "left",
                  livePreview: "3",
                },
                {
                  id: "e-compare-out",
                  fromNode: "n-compare",
                  fromPort: "result",
                  toNode: "n-out",
                  toPort: "value",
                  livePreview: "true",
                },
              ],
            },
            palette: [
              {
                kind: "compare",
                category: "Logic",
                label: "Compare",
                description: "Compares two values and emits a boolean.",
                defaultPorts: [
                  { id: "result", label: "Matches", type: "boolean", direction: "out" },
                  { id: "left", label: "Left", type: "number", direction: "in" },
                  { id: "right", label: "Right", type: "number", direction: "in", defaultValue: 0 },
                ],
              },
              {
                kind: "ternary",
                category: "Logic",
                label: "Branch",
                description: "Selects between two values based on a condition.",
                defaultPorts: [
                  { id: "out", label: "Result", type: "any", direction: "out" },
                  { id: "cond", label: "Condition", type: "boolean", direction: "in", defaultValue: true },
                  { id: "whenTrue", label: "True", type: "any", direction: "in" },
                  { id: "whenFalse", label: "False", type: "any", direction: "in" },
                ],
              },
            ],
          },
        },
        TemplateExpression: {
          props: {
            graph: {
              nodes: [
                {
                  id: "n-name",
                  kind: "prop",
                  title: "userName",
                  x: 48,
                  y: 48,
                  ports: [{ id: "out", label: "Name", type: "string", direction: "out" }],
                },
                {
                  id: "n-role",
                  kind: "literal",
                  title: "Badge Role",
                  x: 48,
                  y: 196,
                  data: { mode: "Admin" },
                  ports: [
                    { id: "out", label: "Role", type: "enum", direction: "out" },
                    {
                      id: "mode",
                      label: "Option",
                      type: "enum",
                      direction: "in",
                      defaultValue: "Admin",
                      enumValues: ["Admin", "Editor", "Viewer"],
                    },
                  ],
                },
                {
                  id: "n-template",
                  kind: "template",
                  title: "Format Label",
                  x: 372,
                  y: 96,
                  data: { separator: " · " },
                  ports: [
                    { id: "text", label: "Formatted", type: "string", direction: "out" },
                    { id: "first", label: "First", type: "string", direction: "in" },
                    { id: "separator", label: "Separator", type: "string", direction: "in", defaultValue: " · " },
                    { id: "second", label: "Second", type: "string", direction: "in" },
                  ],
                },
                {
                  id: "n-output",
                  kind: "output",
                  title: "Label Output",
                  x: 696,
                  y: 124,
                  ports: [{ id: "value", label: "Text", type: "string", direction: "in" }],
                },
              ],
              edges: [
                {
                  id: "e-name",
                  fromNode: "n-name",
                  fromPort: "out",
                  toNode: "n-template",
                  toPort: "first",
                  livePreview: "\"Ava\"",
                },
                {
                  id: "e-role",
                  fromNode: "n-role",
                  fromPort: "out",
                  toNode: "n-template",
                  toPort: "second",
                  livePreview: "\"Admin\"",
                },
                {
                  id: "e-out",
                  fromNode: "n-template",
                  fromPort: "text",
                  toNode: "n-output",
                  toPort: "value",
                  livePreview: "\"Ava · Admin\"",
                },
              ],
            },
            palette: [
              {
                kind: "template",
                category: "Text",
                label: "Format Label",
                description: "Joins text segments into one string.",
                defaultPorts: [
                  { id: "text", label: "Formatted", type: "string", direction: "out" },
                  { id: "first", label: "First", type: "string", direction: "in" },
                  { id: "second", label: "Second", type: "string", direction: "in" },
                ],
              },
            ],
          },
        },
        ReadOnly: {
          props: {
            readOnly: true,
            graph: {
              nodes: [
                {
                  id: "n-price",
                  kind: "prop",
                  title: "unitPrice",
                  x: 56,
                  y: 72,
                  ports: [{ id: "out", label: "Price", type: "number", direction: "out" }],
                },
                {
                  id: "n-math",
                  kind: "math",
                  title: "Multiply",
                  x: 368,
                  y: 72,
                  data: { factor: 1.2 },
                  ports: [
                    { id: "out", label: "Total", type: "number", direction: "out" },
                    { id: "value", label: "Value", type: "number", direction: "in" },
                    { id: "factor", label: "Factor", type: "number", direction: "in", defaultValue: 1.2 },
                  ],
                },
              ],
              edges: [
                {
                  id: "e-price",
                  fromNode: "n-price",
                  fromPort: "out",
                  toNode: "n-math",
                  toPort: "value",
                  livePreview: "25",
                },
              ],
            },
            palette: [],
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof NodeEditor>;
