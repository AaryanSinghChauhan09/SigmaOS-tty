//! tty — print the file name of the terminal connected to standard input.
#![forbid(unsafe_code)]

use std::fs;
use std::io::{self, IsTerminal};

/// Return the terminal device for stdin, or None if not a tty.
pub fn tty_name() -> Option<String> {
    if !io::stdin().is_terminal() {
        return None;
    }
    fs::read_link("/proc/self/fd/0")
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}
