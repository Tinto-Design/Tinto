// Select's previews: the states a design tool or a gallery shows it in, plain data a tool
// reads without running it (docs/component-meta.md). Every value is a literal.
import { Select, type ComponentMeta } from "tinto/components";

export default {
  id: "select",
  title: "Select",
  description:
    "Non-editable single-select dropdown built on nsh/base Select with Tinto theme roles.",
  group: "Components",
  component: Select,
  sections: [
    {
      title: "Selection States",
      description: "Chosen option, placeholder without selection, and cleanable option.",
      states: {
        Default: {
          props: {
            placeholder: "Choose size...",
            value: "256",
            items: [
              { value: "128", label: "128 px" },
              { value: "192", label: "192 px" },
              { value: "256", label: "256 px" },
              { value: "320", label: "320 px" },
            ],
          },
        },
        Placeholder: {
          props: {
            placeholder: "Choose an option...",
            items: [
              { value: "alpha", label: "Alpha" },
              { value: "beta", label: "Beta" },
              { value: "gamma", label: "Gamma", disabled: true },
            ],
          },
        },
        Cleanable: {
          props: {
            cleanable: true,
            placeholder: "Choose category...",
            value: "icons",
            items: [
              { value: "ui", label: "UI", group: "General" },
              { value: "icons", label: "Icons", group: "Media" },
              { value: "fonts", label: "Fonts", group: "Media" },
            ],
          },
        },
      },
    },
    {
      title: "Sizes & Disabled",
      description: "Small for dense toolbars, large for touch layouts, and the disabled state.",
      states: {
        Small: {
          props: {
            size: "small",
            value: "128",
            items: [
              { value: "128", label: "128 px" },
              { value: "256", label: "256 px" },
              { value: "512", label: "512 px" },
            ],
          },
        },
        Large: {
          props: {
            size: "large",
            placeholder: "Select language...",
            items: [
              { value: "en", label: "English" },
              { value: "hr", label: "Hrvatski" },
            ],
          },
        },
        Disabled: {
          props: {
            disabled: true,
            value: "256",
            items: [
              { value: "128", label: "128 px" },
              { value: "256", label: "256 px" },
            ],
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof Select>;
