// Previews for `GreetingCard` (`ComponentMeta`, docs/component-meta.md).
import type { ComponentMeta } from "rayx/components";
import { GreetingCard } from "./GreetingCard";

export default {
  id: "greeting-card",
  title: "Greeting Card",
  description: "A pure-TSX card composed from RayX's component library (`rayx/components`).",
  group: "Components",
  component: GreetingCard,
  sections: [
    {
      title: "Variants",
      description: "Primary and ghost action styles on the card.",
      states: {
        Default: {
          props: {
            title: "Welcome to RayX",
            body: "No app-owned Rust crate required.",
            actionLabel: "Get started",
            variant: "primary",
          },
        },
        Ghost: {
          props: {
            title: "Ghost action",
            body: "Uses the ghost button variant from rayx/components.",
            actionLabel: "Learn more",
            variant: "ghost",
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof GreetingCard>;
