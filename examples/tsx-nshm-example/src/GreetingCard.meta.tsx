// Previews for `GreetingCard` (`ComponentMeta`, docs/component-meta.md).
import type { ComponentMeta } from "tinto/components";
import { GreetingCard } from "./GreetingCard";

export default {
  id: "greeting-card",
  title: "Greeting Card",
  description: "A pure-TSX card composed from Tinto's component library (`tinto/components`).",
  group: "Components",
  component: GreetingCard,
  sections: [
    {
      title: "Variants",
      description: "Primary and ghost action styles on the card.",
      states: {
        Default: {
          props: {
            title: "Welcome to Tinto",
            body: "No app-owned Rust crate required.",
            actionLabel: "Get started",
            variant: "primary",
          },
        },
        Ghost: {
          props: {
            title: "Ghost action",
            body: "Uses the ghost button variant from tinto/components.",
            actionLabel: "Learn more",
            variant: "ghost",
          },
        },
      },
    },
  ],
} satisfies ComponentMeta<typeof GreetingCard>;
