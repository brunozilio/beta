use super::{machine_uses, port_calls};

#[test]
fn machine_uses_are_found_in_every_import_shape() {
    assert_eq!(machine_uses("use std::fs;"), vec!["std::fs"]);
    assert_eq!(
        machine_uses("use std::{\n    io::{self, Write},\n    process::Command,\n};"),
        vec!["std::process"]
    );
    assert_eq!(
        machine_uses("fn home() { std::env::var(\"HOME\"); }"),
        vec!["std::env"]
    );
    assert_eq!(
        machine_uses("let out = io::stdout();"),
        vec!["std::io::stdout"]
    );
}

#[test]
fn machine_uses_ignore_other_modules() {
    assert!(machine_uses("use std::fmt;\nuse std::{io::Write, sync::Arc};").is_empty());
}

#[test]
fn a_lent_port_called_by_method_or_by_trait_is_found() {
    assert_eq!(port_calls("ctx.files.read(path)"), vec!["files.<call>"]);
    assert_eq!(port_calls("Shell::run(&*shell, x)"), vec!["Shell::"]);
    assert!(port_calls("let n = profiles.len();").is_empty());
}
