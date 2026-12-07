use std::{mem::zeroed, os::fd::RawFd};

use libc::{TIOCGWINSZ, getegid, geteuid, getgid, getuid, ioctl, winsize};

use crate::error::{AthenaError, AthenaResult};

/// Get the terminal size in cells from the linux kernel
///
/// Returns a tuple of (rows, columns)
///
/// # Errors
///
/// Any error will be a system level error
///
/// # Unsafe
///
/// Using `libc::ioctl` to get the terminal size from the linux kernel is inherently unsafe
/// OS errors are handled using `std::io::Error::last_os_error`
pub fn terminal_size(fd_stdout: RawFd) -> AthenaResult<(u16, u16)> {
    unsafe {
        let mut winsize: winsize = zeroed();
        if ioctl(fd_stdout, TIOCGWINSZ, &mut winsize) != 0 {
            return Err(AthenaError::from(std::io::Error::last_os_error()).into());
        }
        Ok((winsize.ws_row, winsize.ws_col))
    }
}

/// Returns the real user ID of the calling process from the linux kernel.
///
/// Wraps the `libc::getuid()` function.
///
/// # Safety
///
/// To quote the man-page: "These functions are always successful and never modify `errno`."
#[must_use]
pub fn get_uid() -> u32 {
    unsafe { getuid() }
}
/// Returns the effective user ID of the calling process from the linux kernel.
///
/// Wraps the `libc::geteuid()` function.
///
/// # Safety
///
/// To quote the man-page: "These functions are always successful and never modify `errno`."
#[must_use]
pub fn get_e_uid() -> u32 {
    unsafe { geteuid() }
}
/// Returns the real group ID of the calling process from the linux kernel.
///
/// Wraps the `libc::getgid()` function.
///
/// # Safety
///
/// To quote the man-page: "These functions are always successful and never modify `errno`."
#[must_use]
pub fn get_gid() -> u32 {
    unsafe { getgid() }
}
/// Returns the effective group ID of the calling process from the linux kernel.
///
/// Wraps the `libc::getegid()` function.
///
/// # Safety
///
/// To quote the man-page: "These functions are always successful and never modify `errno`."
#[must_use]
pub fn get_e_gid() -> u32 {
    unsafe { getegid() }
}
