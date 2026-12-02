# Components and theme

`tinto_components` (`tinto::components` in the umbrella) is the Tinto design system in code: the **roles** its components
read (the design system's semantic layer), Tinto's **default theme** (an NSH theme document that maps them onto the
design system's tokens), and its components, each the Figma component of the same name on the NSH base component it
mirrors.
Components are written in Rust and exported to TSX with typed props. The full guide for each component (props,
examples, DO and DON'T) is the `tinto-components` skill in Tinto.Root (`.claude/skills/tinto-components/`).

| Component | Figma | Base |
| --- | --- | --- |
| `Button` | `buttons/Button` | nsh-base `Button` |
| `Slot` | a slot | a view ([below](#slot)) |

## Use it

The library is a UI set of its own, `tinto/components` (`tinto::components::set()`, its specifier
`tinto::components::SPECIFIER`): the components, the meta files' types (`ComponentMeta<C>`, [Meta files](component-meta.md)), Tinto's
roles (`role()` and role-named classes read them, and NSH checks every theme against them) and Tinto's default theme,
the app's theme unless it has one of its own. Every app's set serves it: `#[tinto::native_module]` does, so nothing
names it in `nsh.json` and the app's set registers none of it:

```rust
use tinto::prelude::*;

#[tinto::native_module("my-app/native")]
fn native(registry: &mut Registry) {}
```

A hand-written `#[native_module]` serves it with `Registry::serve`:

```rust
use nsh_core::prelude::*;

#[native_module("my-app/native")]
fn native(registry: &mut Registry) {
    registry.serve(tinto::components::set());
}
```

TSX imports them from `tinto/components`, in every app, and so do the library's own meta files; props are Figma's
properties in camel case (a fragment: `save`, `Icon` and `Badge` are the app's own):

<!-- tsx: fragment -->
```tsx
import { Button } from "tinto/components";

const saveButton = <Button text="Save changes" variant="primary" onPress={save} />;
const inboxButton = (
  <Button text="Inbox" iconLeft={<Icon name="inbox" />} showSlotRight slotRight={<Badge count={3} />} />
);
```

An app's set that registers a component of the library itself is refused when the app is described (NSH names both
sets): serve the library's set instead. Two crates of one app serving it serve it once.

Rust views use the constructors; props are Figma's properties in snake case:

```rust
use tinto::components::prelude::*;

button().text("Save changes").variant(ButtonVariant::Primary).on_press(move || save())
```

`class` and `style` on a component place it (a margin, a width); they never restyle it. A look the library lacks is a new
variant in the library and in Figma.

## Slot

A slot is a place in a component that takes content from outside. A component marks each of its slots with `Slot`,
named as the prop that fills it, around what goes there; a design tool finds the component's slots by it. A slot holds
one item (a component instance or a `<View>` container holding several items), or nothing. What the
component's own code puts into the slot is its default content, and what the component's user passes replaces it:

<!-- tsx: fragment -->
```tsx
import { Text, View, type JSX } from "nsh";
import { Button, Slot } from "tinto/components";

function Dialog(props: { title: string; footer?: JSX.Element }) {
  return (
    <View class="flex-col gap-gap4 p-inset5">
      <Text>{props.title}</Text>
      <Slot name="footer">{props.footer ?? <Button text="Close" />}</Slot>
    </View>
  );
}
```

In a Rust view, `slot()` makes it (its type is `tinto::components::slot::Slot`, by its path: NSH's prelude has a `Slot`
too, the type of a slot prop):

```rust
use tinto::components::prelude::*;

slot()
    .name("footer")
    .child(props.footer.place(|f| f))
    .child(when(move || props.footer.get().is_none(), || button().text("Close")))
```

- **Empty**, it shows nothing in the running app and takes no space: it is out of the layout, so its parent's `gap`
  is not taken for it either, and it comes back when content comes.
- **In design mode only** (NSH's `design_mode()`: a design tool started the app), an empty slot draws a box a design
  tool can drop into, from roles: the `intent-primary-bg-translucent` tint, a dashed `border-width-outline` edge in
  `intent-primary-accent`, `radius-default` corners, at least `spacing-default-lvl5-height` each way, and the slot's
  name in `text-small-regular` and `surface-text-subtle`, inset by `spacing-small-lvl5-inset`. A component that sizes
  the place (styles on the `slot()` it draws) gets the box at that size: its styles come after the slot's own.
- **A design tool finds it** in a Rust view as in TSX: `Slot` tells NSH's design mode that it is the place of the slot
  of its name, of the component that drew it (NSH's `design_slot`, a dev build's only), so the slot is listed under
  that component, empty or filled. Name it as the prop that fills it in JS (`slotLeft`, not `slot_left`). A slot the
  component's code makes only on a condition (`Button`'s `showSlotLeft`) is not there while the condition is off.
- **Holding one element**, it is a box around that element, laid out as it is without the slot.
- **Two or more things** in one slot are a mistake of the code that gives them: a dev build warns once, naming the
  slot, and shows them all.
- **A slot's props through it.** The props and press handlers a component places on its slot (a trigger's) reach
  the one element inside a `Slot`: NSH looks through a component whose root has only styles of its own and places
  its children, while it holds one element.

## Meta files

Each component ships its meta file beside its source, `crates/tinto_components/src/<name>.meta.tsx`
(`button.meta.tsx`): plain data typed with `ComponentMeta<C>`, importing the component and the type from
`tinto/components`, with an `id` unique in the crate and literal props, so a design tool shows Tinto's components in their
states with nothing written by the app (see [Meta files](component-meta.md)). A new component lands with its meta file;
`crates/tinto_components/tests/meta_files.rs` checks that every component the set registers has one, literal, and that
each state renders.

A file the library ships (an icon, a font) goes in the crate's `assets/` and is listed by its set
(`registry.assets(assets!())` in `set()`): TSX imports it checked at build time
(`import star from "asset:/@tinto_components/icons/star.svg"`), and Tinto's [asset service](services/assets.md) lists it
in the catalog without the app naming the package. The library ships none yet.

## The theme

Tinto's components read **roles**, never tokens: names such as `intent-primary-bg`, `spacing-default-lvl5-height` or
`text-default-title1-bold`. They are declared once in `crates/tinto_components/roles.json` (name, value type, doc, and
`required` for the roles a component reads). A **theme** is any NSH theme document that maps them onto tokens of its
own; its modes are its **modifiers**.

Rust reads a role through its typed constant, `tinto::components::theme::roles` (generated from `roles.json`:
`roles::INTENT_PRIMARY_BG_HOVER`, `roles::SPACING_DEFAULT_LVL5_HEIGHT`), with `value(role)`: inside a binding it
follows every change (a picked context, a patch, another theme), and it gives the type's default when the theme maps
the role onto nothing. `IntentRoles` and `ComponentSize::roles()` (`SizeRoles`, `level(n)`) pick roles by a
component's variant, size and level.

```rust
use nsh_core::prelude::*;
use tinto::components::prelude::*;

view()
    .bg(move || value(roles::SURFACE_PANEL1))
    .p(move || px(value(roles::SPACING_INSET5)))
    .child(text("Settings").typography(move || value(roles::TEXT_H3)))
```

In TSX, classes name roles: a color role by its name, a namespaced role without its namespace's prefix, a text style
by its typography role: `bg-surface-app`, `text-intent-primary-text`, `gap-gap4`, `p-inset5`, `h-default-lvl5-height`,
`rounded-default`, `rounded-4`, `text-default-regular` (family, size, weight, line height and letter spacing at once),
`shadow-md`. `role("intent-primary-bg")` reads one by name.

**Tinto's default theme**, `crates/tinto_components/theme.json`, names its tokens by their DTCG paths
(`theme-colors-surfaces-app`) and has the design system's modes as modifiers:

| Modifier | Contexts | Picked by |
| --- | --- | --- |
| `colorMode` | light, dark | the theme service: following the system's light or dark, or the app's choice |
| `accent` | cyan, sky, blue | the theme service's `set_context("accent", "sky")` (TS `setContext`), or NSH's `set_modifier` |
| `density` | desktop, touch | `set_context("density", "touch")`, or `set_modifier` |
| `os` | windows, macos, gnome, kde | `set_context("os", "macos")`, or `set_modifier` |

Tinto sets no modifier itself. With the [theme service](services/theme.md) (the `tinto` feature `theme`, `add_theme` /
`addTheme()`), light and dark follow the system's color scheme or the app's choice. Without it, the theme shows
`colorMode`'s default, light, and the app picks contexts with `set_modifier`. For one part of the app,
`<ThemeScope modifiers={{ accent: "blue" }}>`. `modifier("accent")` says what is picked.

## Another theme, and tweaks

- **An app's own document** (`nsh.json`'s `"theme"`, `Root::theme`, or `set_theme` / `setTheme` at run time) replaces
  Tinto's: it has tokens of its own and maps Tinto's roles onto them (each role onto a semantic token that references
  its palette). The gallery's [sample theme](../examples/gallery/themes/sample.json) is one.
- **A patch over Tinto's theme** (`nsh.json`'s `themeOverrides`, `update_tokens(patch)`, `updateTheme(patch)`)
  changes some of its values by the default theme's token names, or re-points a role in its `roles`. A literal value
  is the same in every mode; a value that references a token following the modes, or a role re-pointed onto another
  semantic token, keeps a value per mode:

```rust
use nsh_core::element::{Patch, PatchValues, update_tokens};

update_tokens(
    Patch::new()
        .value("platform-density-size-default-borders-radius", 10.0_f32) // every mode
        .role("interaction-focus-ring", "theme-colors-intents-primary-bg"), // follows the modes
);
```

**Moving from an older Tinto theme:** `nsh theme convert` is only for a complete theme of the app's own, which must
then map Tinto's roles; an app that only tweaked some of Tinto's tokens moves those values into a patch keyed by the new
token names (the DTCG path in kebab case, `theme-colors-intents-primary-bg`), or re-points a Tinto role in the patch's
`roles`.

The `tinto-components` skill's `references/theming.md` has the details and the examples.

## Where it comes from

`crates/tinto_components/theme.json` is Tinto.Dtcg's export of the design system's DTCG files (in Tinto.Design) with the
role map (`tokens/dtcg/tinto.role-map.json`, which names the token of every role) and `roles.json`, run by the
`tinto-components` skill's `theme_export.py`: after a change to any of them, run `write` from Tinto.Root, and `check`
before committing. Never edit it by hand. `build.rs` makes `theme::roles` from `roles.json` when the crate builds.

## The gallery

[`examples/gallery`](../examples/gallery/README.md) is a mixed NSH app whose screens are TSX, so they reload as you save:
every component's Figma properties in a playground, its variants and sizes, and the Figma page's examples, with a
toolbar that switches the theme document (Tinto's or the sample theme), the color mode and each modifier's context. Run it with `cargo run -p tinto-cli -- app -C examples/gallery`. run
