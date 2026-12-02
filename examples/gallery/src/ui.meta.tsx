// Multi-entry Meta v2 previews for the gallery's layout and helper components.
import { Button, type ComponentMeta } from "tinto/components";
import { Choice, CountBadge, Example, Note, Page, Section, Stage } from "./ui";

const noop = () => {};

export default [
  {
    id: "gallery-page",
    title: "Page",
    description: "A component's gallery page: its title, subtitle, source reference, and sections.",
    group: "Gallery/UI",
    size: { width: 720, height: 240 },
    component: Page,
    states: {
      Default: {
        props: {
          title: "Button",
          subtitle: "A labelled control that starts an action.",
          source: "Figma buttons/Button · tinto_components::button::Button",
          children: <Button text="Save changes" variant="primary" />,
        },
      },
    },
  } satisfies ComponentMeta<typeof Page>,
  {
    id: "gallery-section",
    title: "Section",
    description: "A titled section inside a gallery page, with an optional description over its content.",
    group: "Gallery/UI",
    size: { width: 640, height: 160 },
    component: Section,
    states: {
      Default: {
        props: {
          title: "Variants",
          description: "Each variant at rest and disabled.",
          children: <Button text="Button" variant="primary" />,
        },
      },
    },
  } satisfies ComponentMeta<typeof Section>,
  {
    id: "gallery-stage",
    title: "Stage",
    description: "A surface frame (`surface-panel1`) where gallery component examples sit.",
    group: "Gallery/UI",
    size: { width: 480, height: 100 },
    component: Stage,
    states: {
      Row: {
        props: {
          children: <Button text="Primary" variant="primary" />,
        },
      },
      Column: {
        props: {
          column: true,
          children: <Button text="Stacked" />,
        },
      },
    },
  } satisfies ComponentMeta<typeof Stage>,
  {
    id: "gallery-example",
    title: "Example",
    description: "A captioned usage example with a title, description, and Stage container.",
    group: "Gallery/UI",
    size: { width: 480, height: 160 },
    component: Example,
    states: {
      Default: {
        props: {
          title: "Primary action",
          description: "Use primary for the main action on a screen.",
          children: <Button text="Save changes" variant="primary" />,
        },
      },
    },
  } satisfies ComponentMeta<typeof Example>,
  {
    id: "gallery-note",
    title: "Note",
    description: "A small subtle label placed beside a component or matrix row.",
    group: "Gallery/UI",
    component: Note,
    states: {
      Default: {
        props: {
          children: "Pressed 0 times",
        },
      },
    },
  } satisfies ComponentMeta<typeof Note>,
  {
    id: "gallery-choice",
    title: "Choice",
    description: "A row of small option buttons for picking one value in the gallery toolbar and playgrounds.",
    group: "Gallery/UI",
    component: Choice,
    states: {
      Default: {
        props: {
          label: "Size",
          options: ["small", "default", "large"],
          value: "default",
          onChange: noop,
        },
      },
      Aligned: {
        props: {
          label: "variant",
          options: ["neutral", "primary", "danger"],
          value: "primary",
          aligned: true,
          onChange: noop,
        },
      },
    },
  } satisfies ComponentMeta<typeof Choice<string>>,
  {
    id: "gallery-count-badge",
    title: "CountBadge",
    description: "A compact danger-tinted numeric badge used inside button slots.",
    group: "Gallery/UI",
    component: CountBadge,
    states: {
      Default: {
        props: { count: 3 },
      },
      DoubleDigit: {
        props: { count: 24 },
      },
    },
  } satisfies ComponentMeta<typeof CountBadge>,
];
