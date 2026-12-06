// SPDX-License-Identifier: GPL-3.0-only

//! The debug-only launch seams: the control-flag parser, its usage text, the server-token notice
//! and the smoke-quit reader.
//!
//! The binary reads these only in a debug build: a release build ignores both the flags and the
//! `RIVERCROSSING_CONTROL_*` variables. The parser is pure and returns its refusal as text, so a
//! unit test drives every flag without exiting the process.

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use craft::automation::args::{
    ControlOptions, OptionsError, Source, USAGE_EXIT_CODE, control_port,
};

#[cfg(test)]
mod tests;

/// The usage lines that `--help` prints.
///
/// `--control-token <HEX>` stays accepted for the Tier B smoke and the craft flag set but is
/// absent here on purpose: an inline token is readable in a process listing and in the shell
/// history, so `--control-token-file` is the only documented form.
const USAGE: &str = "\
usage: rivercrossing [--control <PORT>] [--control-token-file <PATH>]
  --control <PORT>             listen on 127.0.0.1:<PORT> (0 picks a free port)
  --control-token-file <PATH>  read the 64-hex token from a file
  --help, -h                   print these flags and exit
";

/// What the command line asked the app to do before it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlOutcome {
    /// Print the usage and exit successfully.
    Help,
    /// Start the control server over these options.
    Options(ControlOptions),
}

/// Parse `--control`, `--control-token`, `--control-token-file`, `--help` and `-h`.
///
/// Hand-rolled rather than `clap`: the parser only crafts a craft `ControlOptions` out of four
/// debug-only flags, so a full CLI parser would outweigh the four arms. `--control-token` is
/// parsed but not documented in [`help_text`]: the smoke harness uses it, while an operator can
/// keep a token out of the process listing and the shell history with `--control-token-file`.
///
/// # Errors
///
/// Return the usage-error text for an unrecognised argument, a flag with no value, or a
/// `--control` value that is not a port.
pub fn parse_control_flags(args: &[String]) -> Result<ControlOutcome, String> {
    let mut options = ControlOptions::default();
    let mut index = 0;
    while let Some(argument) = args.get(index) {
        match argument.as_str() {
            "--help" | "-h" => return Ok(ControlOutcome::Help),
            "--control" => {
                let value = next_value(args, &mut index, "--control <PORT>")?;
                let port = control_port(&value).map_err(|_| not_a_port(value))?;
                options.port = Some(port);
                options.sources.port = Some(Source::Flag);
            }
            "--control-token" => {
                options.token = Some(next_value(args, &mut index, "--control-token <HEX>")?);
                options.sources.token = Some(Source::Flag);
            }
            "--control-token-file" => {
                options.token_file = Some(PathBuf::from(next_value(
                    args,
                    &mut index,
                    "--control-token-file <PATH>",
                )?));
                options.sources.token_file = Some(Source::Flag);
            }
            other => return Err(format!("unrecognised argument `{other}`")),
        }
        index = index.saturating_add(1);
    }
    Ok(ControlOutcome::Options(options))
}

/// Return the value after the flag at `index`, advancing `index` onto it.
///
/// # Errors
///
/// Return the missing-value text when the flag is the last argument.
fn next_value(args: &[String], index: &mut usize, what: &str) -> Result<String, String> {
    *index = index.saturating_add(1);
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("missing value for {what}"))
}

/// Return the self-quit delay the `RIVERCROSSING_SMOKE_QUIT_AFTER_MS` value names.
///
/// `Ok(None)` means the variable is unset. A malformed value returns its report so the binary can
/// print it on stderr and still read the value as no delay, so a typo becomes a warning instead of
/// a window that never quits by itself.
///
/// # Errors
///
/// Return the report text when *value* is set but is not a millisecond count.
pub fn smoke_quit_delay(value: Option<&str>) -> Result<Option<Duration>, String> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let millis: u64 = raw.parse().map_err(|_| {
        format!(
            "RIVERCROSSING_SMOKE_QUIT_AFTER_MS=`{raw}` is not a millisecond count; the window will not self-quit"
        )
    })?;
    Ok(Some(Duration::from_millis(millis)))
}

/// Return the usage text that `--help` prints.
#[must_use]
pub fn help_text() -> &'static str {
    USAGE
}

/// Return the usage-error text for a `--control` value that is not a port.
fn not_a_port(value: String) -> String {
    OptionsError::NotAPort {
        value,
        shown: "--control <PORT>".to_owned(),
    }
    .to_string()
}

/// Print the usage error with the `error: ` prefix and exit with the usage status.
pub fn usage_exit(error: impl std::fmt::Display) -> ! {
    writeln!(std::io::stderr(), "error: {error}").ok();
    std::process::exit(USAGE_EXIT_CODE)
}

/// Print the control flags and exit successfully.
pub fn help_exit() -> ! {
    write!(std::io::stdout(), "{}", help_text()).ok();
    std::process::exit(0)
}

/// Write the server-token notice to `writer`.
pub fn notice_to(writer: &mut impl std::io::Write, options: &ControlOptions, token: &str) {
    writeln!(writer, "{}", options.token_notice(token)).ok();
}

/// Print the server-token notice to stderr, so a generated token is discoverable.
pub fn notice(options: &ControlOptions, token: &str) {
    notice_to(&mut std::io::stderr(), options, token);
}
