//! The types of a component's meta file: the states a design tool or a gallery shows it in,
//! declared in a `*.meta.tsx` file beside the component as plain data typed with
//! `ComponentMeta<C>`, which the library's set, `tinto/components`, exports:
//!
//! ```tsx
//! import { Button, type ComponentMeta } from "tinto/components";
//!
//! export default {
//!   id: "button",
//!   title: "Button",
//!   group: "Components",
//!   component: Button,
//!   states: { Primary: { props: { text: "Save changes", variant: "primary" } } },
//! } satisfies ComponentMeta<typeof Button>;
//! ```
//!
//! Nothing runs to make a file a meta file: a tool reads the literal `id`, `title`, `group`, `tags`,
//! `description`, `editable`, `scope`, `status`, sections, state names and props without running it,
//! and imports it to show one state. An app's components declare theirs the same way, importing the
//! types from `tinto/components` too. Each of Tinto's components ships its meta file beside its
//! source (`button.meta.tsx`).
//!
//! A meta file may export a single `ComponentMeta` object or an array of `ComponentMeta` objects
//! (`ComponentMetaExport`), each with its own unique `id` in its package:
//!
//! ```tsx
//! import type { ComponentMeta } from "tinto/components";
//! import { Hero, TripPlanner } from "./TripPlanner";
//!
//! export default [
//!   {
//!     id: "trip-planner",
//!     size: { width: 390, height: 844 },
//!     component: TripPlanner,
//!     states: { Default: { props: { traveler: "Ana" } } },
//!   } satisfies ComponentMeta<typeof TripPlanner>,
//!   {
//!     id: "trip-planner-hero",
//!     component: Hero,
//!     scope: { in: [TripPlanner] },
//!     states: { Wide: { props: { destination: "Lisbon" } } },
//!   } satisfies ComponentMeta<typeof Hero>,
//! ] as const;
//! ```
//!
//! A meta file may carry `tags`, words in lower case to find it by (`tags: ["form", "auth"]`).
//!
//! A meta file may describe its component in `description`, Markdown a design tool shows above
//! the states, and group its states in `sections` in place of `states`: each section a `title`,
//! an optional `description` (Markdown too) and its own named `states`, shown in their order. A
//! meta entry has `states`, `sections`, or neither (minimal meta for zero-required-prop components),
//! never both, and a state's name is unique within its entry across its sections, so moving a state
//! from one section to another changes nothing that names it.
//!
//! A `title` or a `description` is a string literal, or a template literal with no substitution.
//!
//! Orthogonal governance fields control how a design tool treats a component:
//! - `editable`: visual editing mode (`"full"`, `"styles"`, `"none"`, boolean, or `{ mode, reason? }`).
//! - `scope`: where the component may be placed or imported (`"global"`, `"canvas"`, `"internal"`,
//!   `"window"`, or `{ in: [...], slot? }`).
//! - `status`: lifecycle status (`"draft"`, `"stable"`, `"deprecated"`, or
//!   `{ kind: "deprecated", reason?, replacedBy? }`).
//!
//! A state may add `services`: a function a design host runs to register, in the instance's own
//! scope, the services that state shows its data with (a fake of a view model, say). It gets
//! the scope's registrations ([`META_SERVICES`]), and it is the one part of the file a tool
//! runs rather than reads.

use nsh_core::element::TsAlias;

/// The visual editing mode for a workspace component in a design tool.
pub const COMPONENT_EDITABLE_MODE: TsAlias = TsAlias {
    name: "ComponentEditableMode",
    ts: r#""none" | "styles" | "full""#,
    doc: "The visual editing mode of a workspace component in a design tool: `\"full\"` allows \
          all visual edits, `\"styles\"` allows theme-role class/token edits only, and `\"none\"` \
          is visual inspect-only.",
};

/// Whether and how a workspace component may be visually edited in a design tool.
pub const COMPONENT_EDITABLE: TsAlias = TsAlias {
    name: "ComponentEditable",
    ts: r#"boolean | "styles" | "full" | { readonly mode: ComponentEditableMode; readonly reason?: string }"#,
    doc: "Visual editability policy for a workspace component: `true` / `\"full\"`, `\"styles\"`, \
          `false` / `\"none\"`, or an object `{ mode, reason? }`. Library components, Rust \
          components, and out-of-workspace files are always read-only.",
};

/// Where a component may be placed on the canvas or imported in code.
pub const COMPONENT_SCOPE: TsAlias = TsAlias {
    name: "ComponentScope",
    ts: r#""global" | "canvas" | "internal" | "window" | { readonly in: readonly (((props: any) => unknown) | string)[]; readonly slot?: string | readonly string[] }"#,
    doc: "Placement and import scope of a component: `\"global\"` (default, usable anywhere), \
          `\"canvas\"` (top-level canvas/screen only), `\"internal\"` (workspace-internal, not for \
          general placement), `\"window\"` (desktop `<Window>` shell), or `{ in: [...], slot? }` \
          scoped to specific parent components or directory globs.",
};

/// The lifecycle status of a component.
pub const COMPONENT_STATUS: TsAlias = TsAlias {
    name: "ComponentStatus",
    ts: r#""draft" | "stable" | "deprecated" | { readonly kind: "deprecated"; readonly reason?: string; readonly replacedBy?: ((props: any) => unknown) | string }"#,
    doc: "Lifecycle status of a component: `\"draft\"`, `\"stable\"` (default), `\"deprecated\"`, \
          or `{ kind: \"deprecated\", reason?, replacedBy? }`.",
};

/// A component's meta: the states a design tool or a gallery shows it in, declared in a
/// `*.meta.tsx` file beside it as plain data typed with this alias (`export default { … }
/// satisfies ComponentMeta<typeof Card>` or as an element of `export default [ … ] as const`).
/// Nothing runs to make it one: a tool reads the literal `id`, `title`, `group`, `tags`,
/// `size`, `editable`, `scope`, `status`, state names and props without running the file, and
/// imports it to show one.
pub const COMPONENT_META: TsAlias = TsAlias {
    name: "ComponentMeta<C>",
    ts: "{ readonly id: string; readonly title?: string; readonly description?: string; \
         readonly group?: string; readonly tags?: readonly string[]; \
         readonly size?: { readonly width: number; readonly height: number }; \
         readonly component: C; \
         readonly editable?: ComponentEditable; \
         readonly scope?: ComponentScope; \
         readonly status?: ComponentStatus } & \
         ({ readonly states?: { readonly [name: string]: \
         MetaState<C extends (props: infer P) => unknown ? P : never> }; readonly sections?: never } | \
         { readonly sections?: readonly \
         MetaSection<C extends (props: infer P) => unknown ? P : never>[]; readonly states?: never })",
    doc: "A component's meta, declared in its `*.meta.tsx` file: a stable `id` (unique in \
          its package, the app's project or a library's crate, and kept when the file moves), a \
          `title` and `group` to list it under, a `description` (Markdown), `tags` to find it by \
          (words in lower case, any number), the `component`, optional governance fields \
          (`editable`, `scope`, `status`), and optionally either its named `states` or its \
          `sections`, each a `title`, a `description` and named `states` of its own (never both; \
          omitting both synthesizes `{ Default: {} }` when the component has no required props). \
          A component with no natural size (a screen, which fills what it is given) adds the \
          `size`, in points, a tool shows it at; one with a natural size leaves it out.",
};

/// The default export shape of a `*.meta.tsx` file: one component's meta or a list of them.
pub const COMPONENT_META_EXPORT: TsAlias = TsAlias {
    name: "ComponentMetaExport",
    ts: "ComponentMeta<(props: any) => unknown> | readonly ComponentMeta<(props: any) => unknown>[]",
    doc: "The default export shape of a `*.meta.tsx` file: a single `ComponentMeta` entry or \
          a readonly array of `ComponentMeta` entries.",
};

/// A section of a component's meta ([`COMPONENT_META`]): a `title`, an optional
/// `description` (Markdown) and its own named states, which a design tool shows under the title,
/// in the order the sections are written. A section has no id: a state is named once within its
/// entry, across every section, so what names a state names the entry and the state alone.
pub const META_SECTION: TsAlias = TsAlias {
    name: "MetaSection<P>",
    ts: "{ readonly title: string; readonly description?: string; \
         readonly states: { readonly [name: string]: MetaState<P> } }",
    doc: "A section of a component's meta: a `title`, a `description` (Markdown), and its own \
          named `states`, shown under the title in the order the sections are written. A state's \
          name is unique within its entry across every section.",
};

/// One named state of a component's meta ([`COMPONENT_META`]): the props it
/// is shown with, and the services it adds to the instance's own scope ([`META_SERVICES`]).
pub const META_STATE: TsAlias = TsAlias {
    name: "MetaState<P>",
    ts: "{ readonly props?: Partial<P>; readonly services?: (scope: MetaServices) => void }",
    doc: "A named state of a component's meta: the props it is shown with (those left out \
          keep the component's defaults), and `services`, a function a design host runs with the \
          instance's own scope's registrations to add the services the state shows its data \
          with (they replace the app's and the design registrations' for that instance alone).",
};

/// What a preview state's `services` gets: the registrations of the instance's own scope, a
/// scope's `ScopeRegistrations` (`createScope(configure)`'s) as a design host passes it, typed
/// here by their shape (tokens are objects; a factory gets the provider it resolves in), so the
/// library names no type of another crate.
pub const META_SERVICES: TsAlias = TsAlias {
    name: "MetaServices",
    ts: "{ \
         addSingleton(token: object, factory: (services: { getRequiredService(token: object): any; getService(token: object): any }) => unknown): MetaServices; \
         addSingletonAs(token: object, factory: (services: { getRequiredService(token: object): any; getService(token: object): any }) => unknown): MetaServices; \
         addScoped(token: object, factory: (services: { getRequiredService(token: object): any; getService(token: object): any }) => unknown): MetaServices; \
         addScopedAs(token: object, factory: (services: { getRequiredService(token: object): any; getService(token: object): any }) => unknown): MetaServices; \
         addTransient(token: object, factory: (services: { getRequiredService(token: object): any; getService(token: object): any }) => unknown): MetaServices; \
         addTransientAs(token: object, factory: (services: { getRequiredService(token: object): any; getService(token: object): any }) => unknown): MetaServices \
         }",
    doc: "The registrations of a preview instance's own scope, what a state's `services` gets: \
          `addSingleton`, `addScoped`, `addTransient` and their `As` forms, each taking a token \
          (a class, a `ServiceToken`, a contract's class) and a factory called with the provider \
          it resolves in. A singleton is one per instance; what is registered here wins over \
          the app's registrations for that instance alone. Startup services belong to the app's \
          root and are not registered here.",
};

/// A component prop taking an icon asset reference (`icon?: IconSrc`): evaluates to `string` at
/// run time (logical path `@<pkg>/<path>` or `asset:/` URI) while signaling to tooling that the
/// prop expects an icon asset (`svg`, `png`, or `webp`).
pub const ICON_SRC: TsAlias = TsAlias {
    name: "IconSrc",
    ts: "string",
    doc: "An icon asset reference (logical path `@<pkg>/<path>` or `asset:/` URI) for monochrome \
          or duotone icons (`svg`, `png`, or `webp`).",
};

/// A component prop taking an illustration asset reference (`illustration?: IllustrationSrc`):
/// evaluates to `string` at run time (logical path `@<pkg>/<path>` or `asset:/` URI) while
/// signaling to tooling that the prop expects an illustration asset (`svg`, `png`, or `webp`).
pub const ILLUSTRATION_SRC: TsAlias = TsAlias {
    name: "IllustrationSrc",
    ts: "string",
    doc: "An illustration asset reference (logical path `@<pkg>/<path>` or `asset:/` URI) for \
          multicolored artwork (`svg`, `png`, or `webp`).",
};

/// A component prop taking an asset reference filtered by kind (`asset?: AssetRef<"theme">`,
/// `asset?: AssetRef<"font" | "locale">`, or `AssetRef` for any kind): evaluates to `string` at
/// run time while carrying the accepted kind union in `K` for tooling.
pub const ASSET_REF: TsAlias = TsAlias {
    name: "AssetRef<K extends string = string>",
    ts: "string",
    doc: "An asset reference (logical path `@<pkg>/<path>` or `asset:/` URI), optionally \
          parameterized by accepted asset kind(s) such as `AssetRef<\"theme\">` or \
          `AssetRef<\"icon\" | \"illustration\">`.",
};
