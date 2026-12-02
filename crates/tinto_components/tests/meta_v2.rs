//! Component Meta v2 governance fields (`editable`, `scope`, `status`), optional minimal meta
//! (omitting both `states` and `sections`), and multi-component `export default [...]` arrays.
//! The type checks run a TypeScript compiler (`support::typecheck`), so they are `#[ignore]`d:
//! `cargo test -p tinto_components --test meta_v2 -- --include-ignored`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use nsh_core::element::declarations;
use support::typecheck;

#[test]
fn meta_v2_declares_governance_fields_and_multi_export() {
    let set = tinto_components::set();
    let ts = declarations(&set, &[]);
    let declared = |name: &str| {
        let start = format!("export type {name} = ");
        ts.lines()
            .find(|line| line.starts_with(&start))
            .unwrap_or_else(|| panic!("no `{start}` in\n{ts}"))
    };
    let meta = declared("ComponentMeta<C>");
    for member in [
        "readonly editable?: ComponentEditable;",
        "readonly scope?: ComponentScope;",
        "readonly status?: ComponentStatus",
    ] {
        assert!(meta.contains(member), "no `{member}` in {meta}");
    }
    assert!(!meta.contains("readonly private"), "{meta}");
    assert!(!ts.contains("PrivateMeta"), "{ts}");
    assert!(declared("ComponentMetaExport").contains("readonly ComponentMeta<"));
    assert_eq!(set.undocumented(), Vec::<String>::new());
}

#[test]
#[ignore = "needs a TypeScript compiler: NSH_TSC, or the one `tinto app check` keeps in NSH's cache"]
fn multi_entry_governance_and_minimal_meta_typecheck() {
    typecheck::check(
        "meta-v2",
        &[
            (
                "multi-entry",
                r#"export default [
  {
    id: "trip-planner",
    title: "Trip planner",
    group: "Screens",
    size: { width: 390, height: 844 },
    component: TripPlanner,
    scope: "canvas",
    editable: "full",
    status: "stable",
    states: { Default: { props: { traveler: "Ana" } } },
  } satisfies ComponentMeta<typeof TripPlanner>,
  {
    id: "trip-hero",
    component: Hero,
    scope: { in: [TripPlanner], slot: "header" },
    editable: { mode: "styles", reason: "Layout locked by TripPlanner." },
    status: "draft",
    states: { Wide: { props: { destination: "Lisbon", wide: true } } },
  } satisfies ComponentMeta<typeof Hero>,
  {
    id: "trip-stat",
    title: "Stat",
    component: Stat,
    scope: { in: [TripPlanner, "src/screens/**"], slot: ["body", "footer"] },
    editable: false,
    status: { kind: "deprecated", reason: "Use Metric", replacedBy: Hero },
    states: { Days: { props: { value: "3", label: "days" } } },
  } satisfies ComponentMeta<typeof Stat>,
  {
    id: "trip-divider",
    component: Divider,
    scope: "internal",
  } satisfies ComponentMeta<typeof Divider>,
] as const;"#,
            ),
            (
                "window-minimal",
                r#"export default {
  id: "main-window",
  component: Divider,
  scope: "window",
} satisfies ComponentMeta<typeof Divider>;"#,
            ),
        ],
        &[
            (
                "wrong-scope",
                r#"export default {
  id: "trip-planner",
  component: TripPlanner,
  scope: "everywhere",
} satisfies ComponentMeta<typeof TripPlanner>;"#,
                &["Type '\"everywhere\"' is not assignable to type 'ComponentScope'"],
            ),
            (
                "wrong-editable",
                r#"export default {
  id: "trip-planner",
  component: TripPlanner,
  editable: "partial",
} satisfies ComponentMeta<typeof TripPlanner>;"#,
                &["Type '\"partial\"' is not assignable to type 'ComponentEditable'"],
            ),
            (
                "wrong-status",
                r#"export default {
  id: "trip-planner",
  component: TripPlanner,
  status: "beta",
} satisfies ComponentMeta<typeof TripPlanner>;"#,
                &["Type '\"beta\"' is not assignable to type 'ComponentStatus'"],
            ),
        ],
    );
}
