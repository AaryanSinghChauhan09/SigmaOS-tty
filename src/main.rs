// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI for the SigmaOS `tty` port — faithful to GNU coreutils tty:
//! getopt_long "s" + --silent/--quiet, exit statuses, GNU diagnostics.
#![forbid(unsafe_code)]

use sigmaos_tty::{quote_locale, stdin_is_tty, stdin_tty_name};
use std::env;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

const TTY_STDIN_NOTTY: u8 = 1;
const TTY_FAILURE: u8 = 2;
const TTY_WRITE_ERROR: u8 = 3;

fn prog() -> Vec<u8> {
    env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"tty".to_vec())
}

fn usage_full(p: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"Usage: ");
    v.extend_from_slice(p);
    v.extend_from_slice(
        b" [OPTION]...\nPrint the file name of the terminal connected to standard input.\n\n  -s, --silent, --quiet   print nothing, only return an exit status\n      --help        display this help and exit\n      --version     output version information and exit\n\nGNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n"
    );
    if !lc_messages_is_en() {
        v.extend_from_slice(TRANSLATION_BUGS_LINE);
    }
    v.extend_from_slice(
        b"Full documentation <https://www.gnu.org/software/coreutils/tty>\nor available locally via: info '(coreutils) tty invocation'\n",
    );
    v
}

fn version() -> &'static str {
    "tty (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by David MacKenzie.\n"
}

fn try_help(p: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"Try '");
    out.extend_from_slice(p);
    out.extend_from_slice(b" --help' for more information.\n");
    out
}

fn fail_bytes(p: &[u8], msg: &[u8], code: u8) -> ExitCode {
    let mut err = std::io::stderr().lock();
    let _ = err.write_all(p);
    let _ = err.write_all(b": ");
    let _ = err.write_all(msg);
    let _ = err.write_all(b"\n");
    let _ = err.write_all(&try_help(p));
    ExitCode::from(code)
}

const TRANSLATION_BUGS_LINE: &[u8] =
    b"Report any translation bugs to <https://translationproject.org/team/>\n";

/// Whether the resolved LC_MESSAGES locale name starts with "en_", which
/// suppresses the translation-bugs line in GNU --help output
/// (coreutils emit_ancillary_info). LC_ALL > LC_MESSAGES > LANG; an
/// "en_*" locale that is not installed resolves to "C" instead.
fn lc_messages_is_en() -> bool {
    let candidate = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(std::env::var_os)
        .find(|v| !v.is_empty())
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_else(|| "C".to_string());
    candidate.starts_with("en_") && locale_installed(&candidate)
}

fn locale_installed(name: &str) -> bool {
    use std::sync::OnceLock;
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    let list = LIST.get_or_init(|| {
        std::process::Command::new("locale")
            .arg("-a")
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    });
    let want = split_locale(name);
    list.iter()
        .map(|e| split_locale(e.trim()))
        .any(|(l, c)| l == want.0 && c == want.1)
}

fn split_locale(name: &str) -> (String, String) {
    match name.split_once('.') {
        Some((l, c)) => (l.to_string(), normalize_codeset(c)),
        None => (name.to_string(), String::new()),
    }
}

fn normalize_codeset(codeset: &str) -> String {
    codeset
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn main() -> ExitCode {
    let p = prog();
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();

    let mut silent = false;
    let mut operand: Option<&[u8]> = None;

    // getopt_long "s": default permutation — options may follow
    // operands; only the FIRST extra operand is diagnosed.
    let mut i = 0;
    let mut end_opts = false;
    while i < args.len() {
        let a = &args[i];
        if end_opts || a.len() < 2 || a[0] != b'-' {
            if operand.is_none() {
                operand = Some(a);
            }
            i += 1;
            continue;
        }
        if a == b"--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if a[1] == b'-' {
            let rest = &a[2..];
            let eqpos = rest.iter().position(|&b| b == b'=');
            let (name, raw) = match eqpos {
                Some(pos) => (&rest[..pos], rest),
                None => (rest, rest),
            };
            // longopts: silent, quiet, help, version
            const NAMES: [&str; 4] = ["silent", "quiet", "help", "version"];
            // getopt vals: silent/quiet share 's'; help/version use the
            // special GETOPT_HELP/VERSION vals — mark them distinct.
            const VALS: [u8; 4] = [b's', b's', 0, 1];
            let matches: Vec<usize> = NAMES
                .iter()
                .enumerate()
                .filter(|(_, n)| n.as_bytes().starts_with(name))
                .map(|(i, _)| i)
                .collect();
            if name.is_empty() {
                if eqpos.is_some() {
                    let mut m = Vec::new();
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(raw);
                    m.extend_from_slice(b"' is ambiguous; possibilities: ");
                    let mut first = true;
                    let mut seen: Vec<u8> = Vec::new();
                    for (k, n) in NAMES.iter().enumerate() {
                        if seen.contains(&VALS[k]) {
                            continue;
                        }
                        seen.push(VALS[k]);
                        if !first {
                            m.push(b' ');
                        }
                        first = false;
                        m.extend_from_slice(b"'--");
                        m.extend_from_slice(n.as_bytes());
                        m.push(b'\'');
                    }
                    return fail_bytes(&p, &m, TTY_FAILURE);
                }
                i += 1;
                continue;
            }
            if matches.is_empty() {
                let mut m = Vec::new();
                m.extend_from_slice(b"unrecognized option '--");
                m.extend_from_slice(raw);
                m.push(b'\'');
                return fail_bytes(&p, &m, TTY_FAILURE);
            }
            // exact match wins
            let chosen = if let Some(e) = matches.iter().find(|&&k| NAMES[k].as_bytes() == name) {
                *e
            } else if matches.len() > 1 {
                let mut m = Vec::new();
                m.extend_from_slice(b"option '--");
                m.extend_from_slice(raw);
                m.extend_from_slice(b"' is ambiguous; possibilities: ");
                let mut first = true;
                let mut seen: Vec<u8> = Vec::new();
                for idx in &matches {
                    if seen.contains(&VALS[*idx]) {
                        continue;
                    }
                    seen.push(VALS[*idx]);
                    if !first {
                        m.push(b' ');
                    }
                    first = false;
                    m.extend_from_slice(b"'--");
                    m.extend_from_slice(NAMES[*idx].as_bytes());
                    m.push(b'\'');
                }
                return fail_bytes(&p, &m, TTY_FAILURE);
            } else {
                matches[0]
            };
            if eqpos.is_some() {
                let mut m = Vec::new();
                m.extend_from_slice(b"option '--");
                m.extend_from_slice(NAMES[chosen].as_bytes());
                m.extend_from_slice(b"' doesn't allow an argument");
                return fail_bytes(&p, &m, TTY_FAILURE);
            }
            match chosen {
                0 | 1 => silent = true, // silent, quiet
                2 => {
                    let mut out = std::io::stdout().lock();
                    let _ = out.write_all(&usage_full(&p));
                    return ExitCode::SUCCESS;
                }
                _ => {
                    print!("{}", version());
                    return ExitCode::SUCCESS;
                }
            }
            i += 1;
            continue;
        }
        // short-option cluster, optstring "s"
        let mut bad: Option<u8> = None;
        for &c in &a[1..] {
            match c {
                b's' => silent = true,
                _ => {
                    bad = Some(c);
                    break;
                }
            }
        }
        if let Some(c) = bad {
            let mut m = Vec::new();
            m.extend_from_slice(b"invalid option -- '");
            m.push(c);
            m.push(b'\'');
            return fail_bytes(&p, &m, TTY_FAILURE);
        }
        i += 1;
    }

    if let Some(op) = operand {
        // GNU diagnoses only argv[optind] — the first extra operand.
        let mut m = Vec::new();
        m.extend_from_slice(b"extra operand ");
        m.extend_from_slice(&quote_locale(op));
        return fail_bytes(&p, &m, TTY_FAILURE);
    }

    if silent {
        return if stdin_is_tty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(TTY_STDIN_NOTTY)
        };
    }

    match stdin_tty_name() {
        Some(name) => {
            let mut out = std::io::stdout().lock();
            if out.write_all(&name).is_err() || out.write_all(b"\n").is_err() {
                return ExitCode::from(TTY_WRITE_ERROR);
            }
            ExitCode::SUCCESS
        }
        None => {
            // "not a tty" goes to stdout via puts().
            let mut out = std::io::stdout().lock();
            if out.write_all(b"not a tty\n").is_err() {
                return ExitCode::from(TTY_WRITE_ERROR);
            }
            ExitCode::from(TTY_STDIN_NOTTY)
        }
    }
}
