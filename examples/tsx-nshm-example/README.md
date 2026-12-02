# Tinto TSX `nshm` Example

A minimal pure-TSX Tinto app that consumes `tinto` as an NSH module (`nshm`) via `nsh.json`
`"dependencies"` with **no `"rust"` field** and no app-owned Rust crate.

- `App.ts` imports `TintoAppBuilder` and `ThemeService` from `"tinto"`.
- `App.tsx`, `src/GreetingCard.tsx`, and `src/GreetingCard.meta.tsx` import `Button` and
  `ComponentMeta` from `"tinto/components"`.
- `tsx-nshm-example.tinto` opens the workspace directly in Tinto Studio.

```sh
tinto app check
tinto app test
tinto app run
```
