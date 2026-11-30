// Meta v2 preview for the RayX Gallery application shell.
import type { ComponentMeta } from "rayx/components";
import { Gallery } from "./gallery";

export default {
  id: "gallery-shell",
  title: "Gallery",
  description: `


    The RayX Gallery shell: sidebar, theme toolbar, and component documentation page.
  `,
  group: "Gallery",
  size: { width: 1080, height: 760 },
  component: Gallery,
  states: {
    Started: {
      props: {
        rayx: "started",
        theme: null,
      },
    },
    Starting: {
      props: {
        rayx: "starting",
        theme: null,
      },
    },
  },
} satisfies ComponentMeta<typeof Gallery>;
