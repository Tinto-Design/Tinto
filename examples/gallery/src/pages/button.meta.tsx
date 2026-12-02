// Meta v2 preview for the gallery's Button documentation page.
import type { ComponentMeta } from "tinto/components";
import { ButtonPage } from "./button";

export default {
  id: "gallery-button-page",
  title: "Button Page",
  description: "Full interactive Button showcase: playground, variants, sizes, and usage examples.",
  group: "Gallery/Pages",
  size: { width: 960, height: 720 },
  component: ButtonPage,
  states: {
    Default: { props: {} },
  },
} satisfies ComponentMeta<typeof ButtonPage>;
