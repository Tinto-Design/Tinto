// Icon's previews (Figma `primitives/Icon`): the states a design tool or a gallery shows it in,
// plain data a tool reads without running it (docs/component-meta.md). Every value is a literal.
import { Icon, type ComponentMeta } from "tinto/components";

export default {
  id: "icon",
  title: "Icon",
  description:
    "Shows one SVG glyph in a square box that takes the text color around it (`currentColor`). Accepts tree-shaken `data:image/svg+xml,...` constants from icon sets or `asset:/` URIs from `assets.toml`.",
  group: "Primitives",
  component: Icon,
  sections: [
    {
      title: "Sizes",
      description:
        "Square edge length presets: **small** (16 pt) for dense UI, **default** (24 pt) for standalone placements, **large** (32 pt) for prominent tiles, and **custom** for explicit dimensions.",
      states: {
        Small: {
          props: {
            icon: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E",
            size: "small",
          },
        },
        Default: {
          props: {
            icon: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E",
          },
        },
        Large: {
          props: {
            icon: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E",
            size: "large",
          },
        },
        Custom: {
          props: {
            icon: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E",
            size: "custom",
            customSize: 40,
          },
        },
      },
    },
    {
      title: "Accessibility",
      description:
        "Standalone icons carry a text alternative through `label` so assistive technologies announce them as images instead of hiding them.",
      states: {
        Labeled: {
          props: {
            icon: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256' fill='currentColor'%3E%3Cpath d='M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z'/%3E%3C/svg%3E",
            label: "Search",
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof Icon>;
