// Meta v2 preview for the Tinto Gallery application shell.
import type { ComponentMeta } from "tinto/components";
import { Gallery } from "./gallery";

export default {
  id: "gallery-shell",
  title: "Gallery",
  description: `


    The Tinto Gallery shell: sidebar, theme toolbar, and component documentation page.
  `,
  group: "Gallery",
  size: { width: 1080, height: 760 },
  component: Gallery,
  states: {
    Started: {
      props: {
        tinto: "started",
        theme: null,
      },
    },
    Starting: {
      props: {
        tinto: "starting",
        theme: null,
      },
    },
  },
} satisfies ComponentMeta<typeof Gallery>;
