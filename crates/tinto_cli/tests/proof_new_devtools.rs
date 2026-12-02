//! A Tinto app made by `tinto new`, with the dev tools it writes, checked and tested against this
//! checkout (LAYER-2), ignored by default: it installs tinto's default nsh into a temporary
//! `TINTO_HOME` and builds the app, which needs the network. `tinto new` pins `tinto` at this `tinto`'s
//! release tag, which cannot hold this work before its release, so the proof writes a test-only
//! path override of the Tinto crates into the generated app, in its temporary directory.
//!
//! ```text
//! cargo test -p tinto-cli --test proof_new_devtools -- --ignored --test-threads=1
//! ```

mod common;

use common::Workspace;
use common::proof::{override_tinto, tinto_ok};

#[test]
#[ignore = "installs nsh and builds a Tinto app (network, many minutes)"]
fn a_new_app_with_the_dev_tools_builds_and_passes_its_test() {
    let home = Workspace::empty();
    let work = Workspace::empty();
    tinto_ok(&home.root, &work.root, &["new", "hello"]);
    let app = work.path("hello");
    let lib = std::fs::read_to_string(app.join("src/lib.rs")).expect("lib.rs");
    assert!(lib.contains(".register::<DevLayer>()"), "{lib}");
    override_tinto(&app);
    tinto_ok(&home.root, &app, &["app", "check"]);
    tinto_ok(&home.root, &app, &["app", "test"]);
}
