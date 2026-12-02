# Component meta files

A component's previews are the states a design tool or a gallery shows it in. They are declared in a
`*.meta.tsx` file beside the component, as plain data typed with `ComponentMeta<C>`, which Tinto's component library
exports from its set, `tinto/components` (`tinto::components::meta::COMPONENT_META`), served by every app's set:

```tsx
// src/components/Card.meta.tsx
import type { ComponentMeta } from "tinto/components";
import { Card } from "./Card";

export default {
  id: "card",
  title: "Card",
  group: "Components",
  component: Card,
  states: {
    Default: { props: { title: "Trip to Zagreb", body: "3 days" } },
    Outlined: { props: { title: "Trip to Zagreb", outlined: true } },
  },
} satisfies ComponentMeta<typeof Card>;
```

- `id`: the component's identity in its meta file, unique in its package (the app's project, or a library's crate). A tool keeps it when
  the file moves or is renamed, so what refers to it does not break.
- `title`, `group`: what a tool lists it as, and under which heading.
- `description`: what the component is for, in Markdown, which a tool shows above its states; left out, it has none.
- `tags`: words in lower case to find it by, any number of them, `tags: ["form", "auth"]`; left out, it has none.
- `component`: the component, imported by name from its module (a TSX file of the app, the app's native module for a
  Rust component of its own, or a library's set: `import { Button } from "tinto/components"`).
- `states`: each named state's `props` (`MetaState<P>`, `Partial` of the component's props); props left out keep
  the component's defaults. A state may add `services`, the services it shows its data with
  ([below](#design-services)).
- `sections`: in place of `states`, the states grouped under titles ([below](#sections)). A file has `states` or
  `sections`, never both. If a component has no required props (or has `scope: "window"`), both `states` and
  `sections` may be omitted — a tool synthesizes a single `{ Default: {} }` state for minimal metas (or renders
  no preview canvas for `scope: "window"`).
- `size`: only for a component with no natural size (a screen, which fills whatever it is given): the size a tool shows
  it at, `size: { width: 390, height: 844 }`, in points. A component with a natural size leaves it out and is shown at
  that size.
- `editable`: visual editing policy (`"full"` | `"styles"` | `"none"`, or `{ mode, reason? }`; defaults to `"full"`
  for workspace TSX components, forced to `"none"` for library or Rust components; [below](#editability-scope-status-and-multi-entry-files)).
- `scope`: where the component may be placed and imported (`"global"` | `"canvas"` | `"internal"` | `"window"` |
  `{ in: [...], slots?: [...] }`; defaults to `"global"`; [below](#editability-scope-status-and-multi-entry-files)).
- `status`: lifecycle status (`"draft"` | `"stable"` | `"deprecated"` | `{ kind: "deprecated", reason?, replacedBy? }`;
  defaults to `"stable"`; [below](#editability-scope-status-and-multi-entry-files)).

Nothing runs to make a file a meta file: a tool reads the literal `id`, `title`, `description`, `group`, `tags`, `size`,
`editable`, `scope`, `status`, sections, state names and props without running it, and imports the file only to show one of its states. Keep them literals; a value written as
code still reaches the component but the tool cannot show it. A state's `services` is the one exception: a function,
which only a design host runs.

The file is the app's own code, committed beside the component and reviewed like it. It is not part of the app's
bundle unless something imports it.

## Sections

A component with many states groups them in `sections`, which a tool shows top to bottom, each under its title with its
description, in the order they are written:

```tsx
export default {
  id: "button",
  title: "Button",
  group: "Components",
  description: "Starts an action. Use **primary** for the one main action of a screen.",
  component: Button,
  sections: [
    {
      title: "Solid variants",
      description: "One per kind of action.",
      states: {
        Neutral: { props: { text: "Button" } },
        Primary: { props: { text: "Button", variant: "primary" } },
      },
    },
    {
      title: "Sizes",
      description: "Smaller and larger than the default.",
      states: {
        Small: { props: { text: "Button", size: "small" } },
        Large: { props: { text: "Button", size: "large" } },
      },
    },
  ],
} satisfies ComponentMeta<typeof Button>;
```

- A section (`MetaSection<P>`) is a `title`, an optional `description` (Markdown) and its own `states`, typed and
  checked as the top level's are. It has no id: what names a state names the file's `id` and the state's name.
- A state's name is unique within its entry across all its sections, so moving a state to another section changes
  nothing that names it. Two entries in the same file may share a state name.
- `title` and `description` are literals: a string, or a template literal with no substitution.
- `states` and `sections` together are refused by the type; a tool refuses the file as well.

## Design services

A view that follows the [app architecture](app-architecture.md) takes its data from a view model and the view model from
services, all resolved in DI. A design tool shows such a view with design implementations instead of the app's, in two
layers.

**`configurePreviews(builder)`**, exported from the app's `App.ts` beside its composition root `configure(builder)`,
registers the design implementations of the app's view models and services, for every preview:

```ts
// App.ts
export function configure(builder: TintoAppBuilder): TintoAppBuilder {
  return builder
    .addPlatform().addSuspension().addAssets().addFonts()
    .addSingletonAs(TripService, () => new DefaultTripService())
    .addScopedAs(TripViewModel, (services) => new DefaultTripViewModel(services.getRequiredService(TripService)));
}

export function configurePreviews(builder: TintoAppBuilder): TintoAppBuilder {
  return builder
    .addSingletonAs(TripService, () => new DesignTripService())        // fake data, or a development service's
    .addSingletonAs(TripStore, () => new InMemoryTripStore());         // never the app's persistent store
}
```

A design tool calls it after `configure`, on the same builder, so its registrations replace the app's (the last
registration of a token wins). Design registrations replace persistent stores with in-memory ones: a preview never
reads or writes the app's data. A `Design<Name>Service` may give fake data or data from a development service. A
view model or a service never asks whether it runs in a design tool: what differs is registered here.

**A state's `services`** then add what that state shows, in the preview instance's own scope (`createScope(configure)`
in [dependency injection](dependency-injection.md#scopes-with-registrations-of-their-own)): for its tokens they win over
the app's and `configurePreviews`' registrations for that instance alone, and its singletons are one per instance.
`scope` has `addSingleton`, `addScoped`, `addTransient` and their `As` forms (`MetaServices`); startup services
belong to the root.

```tsx
// src/screens/Trip.meta.tsx
import type { ComponentMeta } from "tinto/components";
import { Trip } from "./Trip";
import { DesignTripViewModel, TripViewModel } from "./TripViewModel";

export default {
  id: "trip",
  size: { width: 390, height: 844 },
  component: Trip,
  states: {
    Empty: { services: (scope) => scope.addScopedAs(TripViewModel, () => new DesignTripViewModel([])) },
    Long: {
      props: { title: "Two weeks" },
      services: (scope) => scope.addScopedAs(TripViewModel, () => new DesignTripViewModel(LONG_TRIP)),
    },
  },
} satisfies ComponentMeta<typeof Trip>;
```

The order of composition, for each instance: `configure`, `configurePreviews`, the state's `services`, then the
state's `props`.

An app composed in Rust (its root is `TintoAppBuilder::new()….start()`) puts `configure` and `configurePreviews` in an
`App.ts` beside its `App.tsx` all the same, composing through the TS builder and its extensions: Tinto's builder
methods are its camelCase twins, and the app's own Rust extensions are exported to TS with `#[app_extension]`
(`addWeather()`), so `configure` registers what the Rust root does and `configurePreviews` replaces it.

## Editability, scope, status, and multi-entry files

Component Meta v2 models editability, placement/import scoping, lifecycle status, and multi-component meta files with
first-class fields on `ComponentMeta<C>`:

- **`editable` (`ComponentEditable` / `ComponentEditableMode`)**: controls visual editing in design tools:
  - `"full"` (default for workspace TSX components): full layout, structure, and style editing.
  - `"styles"`: style and class edits allowed; structural changes (move, insert, delete) refused.
  - `"none"`: visual read-only (code-only editing). Library and Rust components are always treated as `"none"`.
  - Object form `{ mode: "full" | "styles" | "none", reason?: string }` attaches an explanatory message shown when an
    action is disabled.
- **`scope` (`ComponentScope`)**: declares where a component may be placed in designs and imported in TSX code:
  - `"global"` (default): usable anywhere on canvases, frames, slots, and TSX imports.
  - `"canvas"`: intended for top-level design canvases only (not nested inside component slots).
  - `"internal"`: internal helper component excluded from top-level global browsers and canvases.
  - `"window"`: desktop `<Window>` shell (not renderable inside a design canvas or preview frame; requires no `states`
    or `sections`).
  - `{ in: readonly (ComponentRef | string)[], slots?: readonly string[] }`: scoped to specific parent components
    (imported component references such as `[Menu, ContextMenu]` or `[TripPlanner]`) and/or workspace path globs
    (such as `"src/shell/**"`), optionally restricted to named `slots`.
- **`status` (`ComponentStatus`)**: lifecycle state of the component:
  - `"draft"`, `"stable"` (default), `"deprecated"`, or `{ kind: "deprecated", reason?: string, replacedBy?: ComponentRef | string }`.

### Multi-entry meta files

When one TSX file exports a parent component alongside scoped child helpers (or a desktop window shell), a single
`*.meta.tsx` file can default-export an array of entries typed with `ComponentMetaExport` (`ComponentMeta<any> |
readonly ComponentMeta<any>[]`):

```tsx
// src/screens/TripPlanner.meta.tsx
import type { ComponentMeta, ComponentMetaExport } from "tinto/components";
import { Hero, Stat, TripPlanner } from "./TripPlanner";

export default [
  {
    id: "trip-planner",
    title: "Trip planner",
    group: "Screens",
    size: { width: 390, height: 844 },
    component: TripPlanner,
    states: { Default: { props: { traveler: "Ana" } } },
  } satisfies ComponentMeta<typeof TripPlanner>,
  {
    id: "hero",
    title: "Hero",
    component: Hero,
    scope: { in: [TripPlanner] },
    states: { Wide: { props: { destination: "Lisbon" } } },
  } satisfies ComponentMeta<typeof Hero>,
  {
    id: "stat",
    title: "Stat",
    component: Stat,
    scope: { in: [TripPlanner] },
    editable: { mode: "styles", reason: "Layout structure is owned by TripPlanner." },
    states: { Days: { props: { value: "3", label: "days" } } },
  } satisfies ComponentMeta<typeof Stat>,
] satisfies ComponentMetaExport;
```

- Every entry in a multi-entry file is a full `ComponentMeta<C>` with its own package-unique `id`, `component`,
  optional `title`, `description`, `group`, `tags`, `size`, `editable`, `scope`, `status`, and `states` or `sections`.
- Write each entry `{ … } satisfies ComponentMeta<typeof Hero>` so TypeScript validates its `props` against that
  component's props type.
- Minimal meta entries (such as a zero-required-prop helper or a `scope: "window"` shell) may omit both `states` and
  `sections`:

```tsx
export default {
  id: "app-window",
  title: "App Window",
  component: AppWindow,
  scope: "window",
} satisfies ComponentMeta<typeof AppWindow>;
```

## A library's meta files

A library of components ships its meta files beside each component in its own crate, importing the component and
`ComponentMeta` from the library's set (its specifier, not an app's), with ids unique within the library's package. Tinto's
own components ship theirs with Tinto: `crates/tinto_components/src/button.meta.tsx` beside `button.rs`.

```tsx
// crates/tinto_components/src/button.meta.tsx (an excerpt)
import { Button, type ComponentMeta } from "tinto/components";

export default {
  id: "button",
  title: "Button",
  description: "Starts an action. Use **primary** for the main action of a screen, …",
  group: "Components",
  component: Button,
  sections: [
    {
      title: "Solid Variants",
      description: "Filled buttons, one for each kind of action: …",
      states: {
        Neutral: { props: { text: "Button" } },
        Primary: { props: { text: "Button", variant: "primary" } },
      },
    },
    {
      title: "Sizes",
      description: "The two sizes besides the default one, for dense toolbars and for prominent calls to action.",
      states: {
        Small: { props: { text: "Button", size: "small" } },
        Large: { props: { text: "Button", size: "large" } },
      },
    },
  ],
} satisfies ComponentMeta<typeof Button>;
```

The files ship in the crate's source (its package keeps them), and every app serves the library's set, so a tool can
show the library's components in their states beside the app's own, reading the files from the crate as Cargo has it;
an app writes no meta files for Tinto's components. A new component of Tinto lands with its
meta file: `crates/tinto_components/tests/meta_files.rs` checks that every component the set registers has a
`<snake_name>.meta.tsx` beside its source, written as literals (including `size`, `description`, `sections`, `editable`,
`scope`, and `status`, where declared; an entry with both `states` and `sections`, or naming a state twice, is refused),
with a unique `id`, importing its component from `tinto/components`, and that every state renders in an app serving the
set. What TypeScript accepts and refuses of `size`, `tags`, `sections`, and Component Meta v2 (`editable`, `scope`,
`status`, multi-entry `ComponentMetaExport`, minimal meta defaults) is checked by the crate's `meta_size`, `meta_tags`,
`meta_v2`, and `meta_sections` groups, with the compiler `tinto app check` uses (`-- --include-ignored`).
