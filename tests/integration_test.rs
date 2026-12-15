// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for the SigmaOS `tty` port.

use pretty_assertions::assert_eq;
use sigmaos_tty::{stdin_is_tty, stdin_tty_name};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};

fn our_tty(args: &[&[u8]]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_tty"));
    c.arg0("tty").stdin(Stdio::null());
    for a in args {
        c.arg(OsStr::from_bytes(a));
    }
    c.output().unwrap()
}

fn gnu_tty(args: &[&[u8]]) -> Output {
    let mut c = Command::new("tty");
    c.arg0("tty").stdin(Stdio::null());
    for a in args {
        c.arg(OsStr::from_bytes(a));
    }
    c.output().unwrap()
}

#[test]
fn test_stdin_is_not_a_tty() {
    assert!(!stdin_is_tty());
    assert_eq!(stdin_tty_name(), None);
}

#[test]
fn not_a_tty_output() {
    let out = our_tty(&[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"not a tty\n");
}

#[test]
fn silent_exit_status() {
    let out = our_tty(&[b"-s"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let out = our_tty(&[b"--quiet"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}

#[test]
fn gnu_parity() {
    for args in [
        &[b"-s".as_slice(), b"-s".as_slice()][..],
        &[b"--silent".as_slice()][..],
        &[b"--".as_slice(), b"-s".as_slice()][..],
        &[b"-".as_slice()][..],
        &[b"a".as_slice()][..],
        &[b"a".as_slice(), b"b".as_slice()][..],
        &[b"foo".as_slice(), b"-s".as_slice()][..],
        &[b"-x".as_slice()][..],
        &[b"--bogus".as_slice()][..],
        &[b"--=x".as_slice()][..],
        &[b"--silent=x".as_slice()][..],
        &[b"--si".as_slice()][..],
        &[b"--q".as_slice()][..],
    ] {
        let ours = our_tty(args);
        let gnu = gnu_tty(args);
        assert_eq!(ours.status.code(), gnu.status.code(), "rc for {args:?}");
        assert_eq!(ours.stdout, gnu.stdout, "stdout for {args:?}");
        assert_eq!(ours.stderr, gnu.stderr, "stderr for {args:?}");
    }
}

#[test]
fn help_and_version_parity() {
    for opt in [&b"--help"[..], &b"--version"[..], &b"--h"[..], &b"--v"[..]] {
        let ours = our_tty(&[opt]);
        let gnu = gnu_tty(&[opt]);
        assert_eq!(ours.status.code(), gnu.status.code());
        assert_eq!(ours.stdout, gnu.stdout, "stdout for {opt:?}");
    }
}
