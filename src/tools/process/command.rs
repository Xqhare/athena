use std::{ffi::OsStr, fmt::Display, path::Path};

use nemesis::NemesisResultExt;

use crate::error::{AthenaError, AthenaResult};

/// Execute a command and capture the output.
///
/// Both stdout and stderr are returned in the same String.
///
/// # Arguments
/// - command: The command to run. E.g. "docker"
/// - args: Any arguments to pass. E.g. &["-C", "something"]
/// - execution_dir: The directory you want the command executed in
///
/// # Returns
/// A tuple:
/// - bool: Did the command exit with code 0?
/// - String: stdout & stderr output combined
pub fn run_captured<
    S: AsRef<str> + Display,
    P: AsRef<Path>,
    I: IntoIterator<Item = O>,
    O: AsRef<OsStr>,
>(
    command: S,
    args: I,
    execution_dir: P,
) -> AthenaResult<(bool, String)> {
    let tmp = run_captured_split(command, args, execution_dir)?;
    let message = format!("Stdout: {}\n\nStderr: {}", tmp.1, tmp.2);
    Ok((tmp.0, message))
}

/// Execute a command and capture the output.
///
/// Both stdout and stderr are returned separately
///
/// # Arguments
/// - command: The command to run. E.g. "docker"
/// - args: Any arguments to pass. E.g. &["-C", "something"]
/// - execution_dir: The directory you want the command executed in
///
/// # Returns
/// A tuple:
/// - bool: Did the command exit with code 0?
/// - First String: stdout
/// - Second String: strerr
pub fn run_captured_split<
    S: AsRef<str> + Display,
    P: AsRef<Path>,
    I: IntoIterator<Item = O>,
    O: AsRef<OsStr>,
>(
    command: S,
    args: I,
    execution_dir: P,
) -> AthenaResult<(bool, String, String)> {
    let output = std::process::Command::new(command.as_ref())
        .args(args)
        .current_dir(execution_dir)
        .output()
        .map_err(|e| AthenaError::IoError(e))
        .add_ctx(format!("Unable to execute command '{command}'!"))?;
    let out = String::from_utf8_lossy(&output.stdout).to_string();
    let err = String::from_utf8_lossy(&output.stderr).to_string();

    if output.status.success() {
        Ok((true, out, err))
    } else {
        Ok((false, out, err))
    }
}

/// Execute a command and pass the stdout and stderr of the current process.
///
/// # Arguments
/// - command: The command to run. E.g. "docker"
/// - args: Any arguments to pass. E.g. &["-C", "something"]
/// - execution_dir: The directory you want the command executed in
pub fn run_interactive<
    S: AsRef<str> + Display,
    P: AsRef<Path>,
    I: IntoIterator<Item = O>,
    O: AsRef<OsStr>,
>(
    command: S,
    args: I,
    execution_dir: P,
) -> AthenaResult<()> {
    std::process::Command::new(command.as_ref())
        .args(args)
        .current_dir(execution_dir)
        .status()
        .map_err(|e| AthenaError::IoError(e))
        .add_ctx(format!("Unable to execute command '{command}'!"))?;
    Ok(())
}
