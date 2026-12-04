//! Top-level command surface: the eleven commands, help, version, usage errors, and how `app` hands
//! nsh's arguments over unchanged.

use std::ffi::OsString;
use std::path::PathBuf;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use clap::Parser;
use predicates::prelude::*;
use predicates::str::contains;
use tinto_cli::cli::{Cli, Command as Subcommand, NshCommand, Template};

const COMMANDS: [&str; 11] = [
    "setup", "doctor", "wsl", "lima", "self", "fmt", "app", "nshx", "dev", "new", "serve",
];

fn tinto() -> Command {
    cargo_bin_cmd!("tinto")
}

fn parse(args: &[&str]) -> Cli {
    Cli::try_parse_from(args).unwrap_or_else(|e| panic!("`{}` parses: {e}", args.join(" ")))
}

fn os(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}

#[test]
fn help_lists_exactly_the_eleven_commands_with_one_line_each() {
    let output = tinto()
        .arg("--help")
        .assert()
        .success()
        .get_output()
        .clone();
    let help = String::from_utf8(output.stdout).expect("help is UTF-8");

    let entries: Vec<&str> = help
        .lines()
        .skip_while(|line| !line.starts_with("Commands:"))
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .collect();
    let names: Vec<&str> = entries
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    assert_eq!(names, COMMANDS, "help lists exactly the commands:\n{help}");
    for (line, command) in entries.iter().zip(COMMANDS) {
        assert!(
            line.trim_start()[command.len()..].trim().len() > 3,
            "`{command}` carries a one-line description: {line:?}"
        );
    }
    assert!(
        help.contains("tinto self update"),
        "`self update` is named in the help:\n{help}"
    );
}

#[test]
fn version_prints_tinto_and_tinto_s_version() {
    tinto()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::diff(format!(
            "tinto {}\n",
            env!("CARGO_PKG_VERSION")
        )));
    // tinto ships with Tinto, under the workspace's one version.
    let manifest: toml::Table =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"))
            .expect("the workspace's Cargo.toml")
            .parse()
            .expect("it parses");
    assert_eq!(
        manifest["workspace"]["package"]["version"].as_str(),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn unknown_command_exits_2_and_names_the_problem() {
    for command in ["frobnicate", "help", "build"] {
        tinto()
            .arg(command)
            .assert()
            .code(2)
            .stderr(contains(command).and(contains("Usage:")));
    }
}

#[test]
fn unknown_flag_exits_2_and_names_the_problem() {
    for args in [
        &["setup", "--no-such-flag"][..],
        &["--no-such-flag"][..],
        &["nshx", "status", "--no-such-flag"][..],
    ] {
        tinto()
            .args(args)
            .assert()
            .code(2)
            .stderr(contains("--no-such-flag").and(contains("Usage:")));
    }
}

#[test]
fn no_command_prints_usage_and_exits_2() {
    tinto().assert().code(2).stderr(contains("Usage:"));
}

#[test]
fn setup_accepts_the_documented_flags() {
    let cli = parse(&[
        "tinto",
        "setup",
        "--web",
        "--test",
        "--android",
        "--ios",
        "--all",
        "--check",
        "--yes",
    ]);
    let Subcommand::Setup(setup) = cli.command else {
        panic!("expected setup");
    };
    assert!(setup.web && setup.test && setup.android && setup.ios);
    assert!(setup.all && setup.check && setup.yes);
    assert!(!setup.wsl && setup.clone.is_none());
}

#[test]
fn clone_requires_a_guest() {
    tinto()
        .args(["setup", "--clone"])
        .assert()
        .code(2)
        .stderr(contains("--wsl"));
}

#[test]
fn every_subcommand_parses() {
    for args in [
        &["tinto", "doctor", "--json"][..],
        &["tinto", "wsl", "status", "--json"][..],
        &["tinto", "wsl", "compact", "--clean", "--yes"][..],
        &["tinto", "wsl", "remove", "Ubuntu-24.04"][..],
        &["tinto", "lima", "remove", "tinto", "--yes"][..],
        &["tinto", "self", "update"][..],
        &["tinto", "self", "update", "--check"][..],
        &["tinto", "self", "update", "--release", "1.0.0", "--yes"][..],
        &["tinto", "fmt", "--check"][..],
        &["tinto", "app", "run"][..],
        &["tinto", "nshx", "status", "--json"][..],
        &["tinto", "nshx", "path", "--no-install"][..],
        &["tinto", "nshx", "install", "-C", "app"][..],
        &["tinto", "nshx", "prune", "--yes"][..],
        &["tinto", "nshx", "use", "../nsh"][..],
        &["tinto", "nshx", "use", "nshx-0.5.0-8", "-C", "app"][..],
        &["tinto", "new", "hello"][..],
        &["tinto", "serve", "--dir", "site", "--port", "8081"][..],
    ] {
        parse(args);
    }
}

#[test]
fn app_hands_everything_after_the_command_to_nsh_unchanged() {
    let cli = parse(&[
        "tinto",
        "app",
        "run",
        ".",
        "--target",
        "web",
        "--strict-port",
        "--port",
        "4000",
        "-C",
        "elsewhere",
        "--no-install",
        "--",
        "--app-flag",
        "value",
    ]);
    let Subcommand::App(app) = cli.command else {
        panic!("expected app");
    };
    assert_eq!(app.command(), "run");
    assert_eq!(
        app.args(),
        os(&[
            ".",
            "--target",
            "web",
            "--strict-port",
            "--port",
            "4000",
            "-C",
            "elsewhere",
            "--no-install",
            "--",
            "--app-flag",
            "value"
        ]),
        "tinto's own options after the command and `--` belong to nsh"
    );
    assert_eq!(app.dir, None);
    assert!(!app.no_install);
}

#[test]
fn app_takes_its_own_options_before_the_command() {
    let cli = parse(&[
        "tinto",
        "app",
        "-C",
        "apps/hello",
        "--no-install",
        "test",
        "--target",
        "web",
    ]);
    let Subcommand::App(app) = cli.command else {
        panic!("expected app");
    };
    assert_eq!(app.dir, Some(PathBuf::from("apps/hello")));
    assert!(app.no_install);
    assert_eq!(app.command(), "test");
    assert_eq!(app.args(), os(&["--target", "web"]));

    let cli = parse(&["tinto", "app", "build", "--", "--release"]);
    let Subcommand::App(app) = cli.command else {
        panic!("expected app");
    };
    assert_eq!(app.args(), os(&["--", "--release"]));
}

#[test]
fn app_needs_a_command() {
    tinto()
        .args(["app"])
        .assert()
        .code(2)
        .stderr(contains("Usage: tinto app"));
}

#[test]
fn new_takes_nsh_s_three_templates_and_defaults_to_mixed() {
    let cli = parse(&["tinto", "new", "hello"]);
    let Subcommand::New(new) = cli.command else {
        panic!("expected new");
    };
    assert_eq!(new.template, Template::Mixed);
    assert_eq!(new.dir, PathBuf::from("hello"));
    assert_eq!(new.name, None);

    for (name, template) in [
        ("mixed", Template::Mixed),
        ("ts", Template::Ts),
        ("rust", Template::Rust),
    ] {
        let cli = parse(&["tinto", "new", "app", "--name", "Hello", "--template", name]);
        let Subcommand::New(new) = cli.command else {
            panic!("expected new");
        };
        assert_eq!(new.template, template);
        assert_eq!(new.template.name(), name);
        assert_eq!(new.name.as_deref(), Some("Hello"));
    }

    tinto()
        .args(["new", "app", "--template", "tinto"])
        .assert()
        .code(2)
        .stderr(contains("mixed").and(contains("ts")).and(contains("rust")));
}

#[test]
fn nsh_subcommands_take_their_options() {
    let Subcommand::Nshx {
        command: NshCommand::Path { dir, no_install },
    } = parse(&["tinto", "nshx", "path", "-C", "app", "--no-install"]).command
    else {
        panic!("expected nshx path");
    };
    assert_eq!(dir, Some(PathBuf::from("app")));
    assert!(no_install);

    tinto()
        .args(["nshx"])
        .assert()
        .code(2)
        .stderr(contains("status").and(contains("prune")));
}

#[test]
fn nsh_still_names_the_nshx_group_and_use_takes_a_checkout_or_a_tag() {
    let Subcommand::Nshx {
        command: NshCommand::Status { json, .. },
    } = parse(&["tinto", "nsh", "status", "--json"]).command
    else {
        panic!("`tinto nsh` is `tinto nshx`");
    };
    assert!(json);
    let Subcommand::Nshx {
        command: NshCommand::Use { target, dir },
    } = parse(&["tinto", "nshx", "use", "../nsh", "-C", "app"]).command
    else {
        panic!("expected nshx use");
    };
    assert_eq!(target, "../nsh");
    assert_eq!(dir, Some(PathBuf::from("app")));
    tinto()
        .args(["nshx", "use"])
        .assert()
        .code(2)
        .stderr(contains("CHECKOUT|local|TAG|latest"));
}

#[test]
fn serve_takes_a_directory_and_a_port() {
    let Subcommand::Serve(serve) = parse(&["tinto", "serve"]).command else {
        panic!("expected serve");
    };
    assert_eq!((serve.dir, serve.port), (None, None));
    tinto()
        .args(["serve", "--port", "not-a-port"])
        .assert()
        .code(2)
        .stderr(contains("--port"));
}
