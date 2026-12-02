// Tree's previews: the states a design tool or a gallery shows it in, plain data a tool
// reads without running it (docs/component-meta.md). Every value is a literal.
import { Tree, type ComponentMeta } from "tinto/components";

export default {
  id: "tree",
  title: "Tree",
  description:
    "Virtualized hierarchical tree view with chevron-only expand/collapse by default and Tinto theme roles.",
  group: "Components",
  component: Tree,
  sections: [
    {
      title: "Expansion States",
      description: "Expanded folders with selection and collapsed top-level folders.",
      states: {
        Default: {
          props: {
            defaultExpanded: ["src", "src/ui"],
            defaultSelected: "src/ui/tree.rs",
            items: [
              {
                id: "src",
                label: "src",
                children: [
                  { id: "src/lib.rs", label: "lib.rs" },
                  {
                    id: "src/ui",
                    label: "ui",
                    children: [
                      { id: "src/ui/tree.rs", label: "tree.rs" },
                      { id: "src/ui/select.rs", label: "select.rs" },
                    ],
                  },
                ],
              },
              {
                id: "docs",
                label: "docs",
                children: [
                  { id: "docs/guide.md", label: "guide.md" },
                  { id: "docs/archived.md", label: "archived.md", disabled: true },
                ],
              },
              { id: "README.md", label: "README.md" },
            ],
          },
        },
        Collapsed: {
          props: {
            defaultSelected: "src",
            items: [
              {
                id: "src",
                label: "src",
                children: [{ id: "src/lib.rs", label: "lib.rs" }],
              },
              {
                id: "docs",
                label: "docs",
                children: [{ id: "docs/guide.md", label: "guide.md" }],
              },
              { id: "README.md", label: "README.md" },
            ],
          },
        },
      },
    },
    {
      title: "Sizes & Disabled",
      description: "Small density for compact sidebars and the disabled state.",
      states: {
        Small: {
          props: {
            size: "small",
            defaultExpanded: ["packages"],
            defaultSelected: "packages/core",
            items: [
              {
                id: "packages",
                label: "packages",
                children: [
                  { id: "packages/core", label: "core" },
                  { id: "packages/components", label: "components" },
                ],
              },
              { id: "Cargo.toml", label: "Cargo.toml" },
            ],
          },
        },
        Disabled: {
          props: {
            disabled: true,
            defaultExpanded: ["src"],
            defaultSelected: "src/lib.rs",
            items: [
              {
                id: "src",
                label: "src",
                children: [{ id: "src/lib.rs", label: "lib.rs" }],
              },
              { id: "README.md", label: "README.md" },
            ],
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof Tree>;
