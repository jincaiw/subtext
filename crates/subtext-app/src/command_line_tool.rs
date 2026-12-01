//! Whether the subtext command-line launcher is installed.
//!
//! CotEditor ships a cot shell script in its SharedSupport directory and asks
//! the user to link it into /usr/local/bin; its Integration pane then reports
//! whether that link exists and whether it points at the running application.
//! SubText has the same shape of question to answer, and this module answers it
//! without a GUI, so the answer can be tested.
//!
//! # What counts as installed
//!
//! Two places are looked at, in this order:
//!
//! 1. The conventional link, /usr/local/bin/subtext -- upstream's
//!    preferredLinkURL. It is the one place CotEditor checks.
//! 2. The PATH, for a subtext (or subtext.exe) entry. Upstream can skip this
//!    because it always lives inside a .app, where nothing is on the PATH by
//!    construction; SubText is also installed by unpacking a tarball, where the
//!    binary often *is* on the PATH and there is no link at all. Reporting
//!    "not installed" for a working command would be a lie.
//!
//! The four states are upstream's, with upstream's meanings:
//!
//! | State | Meaning |
//! | ----- | ------- |
//! | NotInstalled | neither place holds a launcher |
//! | ValidTarget | the launcher resolves to the running executable |
//! | DifferentTarget | it resolves to some other file |
//! | InvalidTarget | the link exists but its target does not |
//!
//! # Why DifferentTarget is not an error
//!
//! A developer running cargo run while an installed copy owns the link gets
//! DifferentTarget -- the link really does not point at *this* process. That is
//! upstream's reading of the same situation, and its message says exactly that
//! ("doesn't target the running CotEditor") rather than claiming the link is
//! broken.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// What the subtext launcher is doing, mirroring CotEditor's
/// CommandLineToolManager.Status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// No launcher was found in either place.
    NotInstalled,
    /// A launcher was found, and it resolves to this executable.
    ValidTarget,
    /// A launcher was found, and it resolves to something else.
    DifferentTarget,
    /// The link exists, but what it points at does not.
    InvalidTarget,
}

impl Status {
    /// Whether a launcher was found at all -- upstream's installed.
    pub fn installed(self) -> bool {
        self != Status::NotInstalled
    }

    /// Why the launcher is in this state, for the icon's tooltip.
    ///
    /// Upstream hangs the same three sentences on its StatusImage; the states
    /// that are fine have nothing to explain.
    pub fn message(self) -> Option<&'static str> {
        match self {
            Status::NotInstalled | Status::ValidTarget => None,
            Status::DifferentTarget => {
                Some("The current “subtext” symbolic link doesn’t target the running SubText.")
            }
            Status::InvalidTarget => {
                Some("The current “subtext” symbolic link may target an invalid path.")
            }
        }
    }
}

/// The answer for one machine: a state, and the launcher it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLineTool {
    pub status: Status,
    /// The launcher that was found, or -- when nothing was found -- the
    /// conventional link, so the pane can still say where it looked.
    pub path: Option<PathBuf>,
}

impl CommandLineTool {
    /// Look at this machine.
    pub fn discover() -> Self {
        Self::inspect(
            preferred_link(),
            std::env::current_exe().ok(),
            std::env::var_os("PATH").as_deref(),
        )
    }

    /// Look at the places named, rather than at the machine's own.
    ///
    /// Every input is a parameter so the states can be produced in a test: a
    /// PATH and an executable the test owns, instead of the ones the test
    /// runner happens to have.
    pub fn inspect(
        link: Option<PathBuf>,
        executable: Option<PathBuf>,
        path_var: Option<&OsStr>,
    ) -> Self {
        // The conventional link wins: it is the one upstream checks, and when
        // it exists it is what the user will actually run from a shell.
        if let Some(link) = link.clone()
            && std::fs::symlink_metadata(&link).is_ok()
        {
            return Self {
                status: inspect_link(&link, executable.as_deref()),
                path: Some(link),
            };
        }

        if let Some(found) = path_var.and_then(find_on_path) {
            let status = target_status(&found, executable.as_deref());
            return Self {
                status,
                path: Some(found),
            };
        }

        Self {
            status: Status::NotInstalled,
            path: link,
        }
    }
}

/// The link CotEditor uses, /usr/local/bin/<command>.
///
/// Windows has no such directory: a command is installed by putting it
/// somewhere on the PATH, which find_on_path already covers, so there is no
/// conventional link to check there.
fn preferred_link() -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    Some(PathBuf::from("/usr/local/bin").join(command_name()))
}

/// The name a launcher has: subtext, or subtext.exe on Windows.
fn command_name() -> String {
    format!("subtext{}", std::env::consts::EXE_SUFFIX)
}

/// The first subtext on the PATH.
fn find_on_path(path_var: &OsStr) -> Option<PathBuf> {
    let name = command_name();
    std::env::split_paths(path_var)
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(|directory| directory.join(&name))
        .find(|candidate| candidate.is_file())
}

/// Judge a path that exists: does it lead to this executable?
fn inspect_link(link: &Path, executable: Option<&Path>) -> Status {
    // A dangling link is the one state that is not about *which* file is at the
    // end of the chain but about there being nothing there at all.
    if std::fs::metadata(link).is_err() {
        return Status::InvalidTarget;
    }
    target_status(link, executable)
}

/// Compare what a path resolves to with the running executable.
fn target_status(found: &Path, executable: Option<&Path>) -> Status {
    let (Some(found), Some(executable)) = (canonical(found), executable.and_then(canonical)) else {
        // One of the two cannot be resolved, so nothing can be claimed about
        // them being the same file. "Some other file" is the honest answer: it
        // is certainly not a proven match.
        return Status::DifferentTarget;
    };
    if found == executable {
        Status::ValidTarget
    } else {
        Status::DifferentTarget
    }
}

/// fs::canonicalize, spelled so the call sites read as a comparison.
fn canonical(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of this test's own, so two tests never look at one file.
    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("subtext-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a scratch directory");
        directory
    }

    /// Nothing in either place is "not installed", and the pane can still name
    /// the link it looked for.
    #[test]
    fn nothing_anywhere_is_not_installed() {
        let directory = scratch("missing");
        let link = directory.join(command_name());
        let tool = CommandLineTool::inspect(Some(link.clone()), Some(link), None);
        assert_eq!(tool.status, Status::NotInstalled);
        assert!(!tool.status.installed());
        assert!(tool.path.is_some(), "the pane still names where it looked");
        assert_eq!(tool.status.message(), None);
    }

    /// A launcher that *is* this executable is the state upstream calls valid --
    /// and the one the pane draws with a checkmark.
    #[test]
    fn a_launcher_that_is_this_executable_is_valid() {
        let directory = scratch("valid");
        let executable = directory.join(command_name());
        std::fs::write(&executable, b"#!/bin/sh\n").expect("a stand-in executable");
        let tool =
            CommandLineTool::inspect(Some(executable.clone()), Some(executable.clone()), None);
        assert_eq!(tool.status, Status::ValidTarget);
        assert!(tool.status.installed());
        assert_eq!(tool.path.as_deref(), Some(executable.as_path()));
        assert_eq!(tool.status.message(), None);
    }

    /// A launcher that leads somewhere else is reported as such rather than as
    /// missing: the user has a subtext command, and it is the wrong one.
    #[test]
    fn a_launcher_that_leads_elsewhere_is_a_different_target() {
        let directory = scratch("different");
        let executable = directory.join("subtext-running");
        let other = directory.join(command_name());
        std::fs::write(&executable, b"#!/bin/sh\n").expect("a stand-in executable");
        std::fs::write(&other, b"#!/bin/sh\n").expect("a stand-in launcher");
        let tool = CommandLineTool::inspect(Some(other.clone()), Some(executable), None);
        assert_eq!(tool.status, Status::DifferentTarget);
        assert!(tool.status.installed());
        assert_eq!(tool.path.as_deref(), Some(other.as_path()));
        assert!(tool.status.message().is_some(), "the icon explains itself");
    }

    /// A link with nothing at the end of it is not "not installed": something is
    /// there, and it is broken.
    #[cfg(unix)]
    #[test]
    fn a_dangling_link_is_an_invalid_target() {
        let directory = scratch("dangling");
        let executable = directory.join("subtext-running");
        std::fs::write(&executable, b"#!/bin/sh\n").expect("a stand-in executable");
        let link = directory.join(command_name());
        std::os::unix::fs::symlink(directory.join("gone"), &link).expect("a dangling link");
        let tool = CommandLineTool::inspect(Some(link), Some(executable), None);
        assert_eq!(tool.status, Status::InvalidTarget);
        assert!(tool.status.installed());
    }

    /// The PATH is the second place, and it is enough on its own: a tarball
    /// install has no link, and a command that runs is installed.
    #[test]
    fn a_launcher_on_the_path_counts() {
        let directory = scratch("path");
        let executable = directory.join(command_name());
        std::fs::write(&executable, b"#!/bin/sh\n").expect("a stand-in executable");
        let path_var = std::env::join_paths([&directory]).expect("a one-entry PATH");
        let tool = CommandLineTool::inspect(
            Some(directory.join("no-such-link")),
            Some(executable.clone()),
            Some(&path_var),
        );
        assert_eq!(tool.status, Status::ValidTarget);
        assert_eq!(tool.path.as_deref(), Some(executable.as_path()));
    }

    /// Empty PATH entries mean the current directory to a shell, and a subtext
    /// found that way is not an installation.
    #[test]
    fn an_empty_path_entry_is_skipped() {
        let path_var = std::env::join_paths(["", ""]).expect("a PATH of separators");
        assert_eq!(find_on_path(&path_var), None);
    }
}
