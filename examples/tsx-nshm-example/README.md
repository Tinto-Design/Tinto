# RayX TSX `nshm` Example

A minimal pure-TSX RayX app that consumes `rayx` as an NSH module (`nshm`) via `nsh.json`
`"dependencies"` with **no `"rust"` field** and no app-owned Rust crate.

- `App.ts` imports `RayXAppBuilder` and `ThemeService` from `"rayx"`.
- `App.tsx`, `src/GreetingCard.tsx`, and `src/GreetingCard.meta.tsx` import `Button` and
  `ComponentMeta` from `"rayx/components"`.
- `tsx-nshm-example.xworkspace` opens the workspace directly in RayX Studio.

```sh
rayx app check
rayx app test
rayx app run
```
