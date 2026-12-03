//! *Start Speaking* and *Stop Speaking*.
//!
//! CotEditor leaves both to AppKit: `NSTextView.startSpeaking(_:)` reads the
//! selection, or the whole text when there is no selection, and
//! `stopSpeaking(_:)` ends it. GPUI has no speech API — the kit's optional
//! `speech` feature is microphone *recognition*, not synthesis — so the work is
//! done by the platform's own speech command, started as a child process with
//! the text handed over on standard input.
//!
//! A child process rather than a linked library, for the reason
//! [`crate::file_browser`] shells out to `gio` and `powershell`: the platforms
//! ship a synthesizer that already speaks in the user's configured voice, and
//! binding one would add an audio stack to the build for a menu item that reads
//! text aloud. Nothing here interpolates the text into a shell string: the
//! script and the arguments are fixed, and the document only ever travels down
//! the pipe (or, on Linux, as a single `argv` entry).
//!
//! Only macOS is exercised by this project's tests and manual runs. The Windows
//! and Linux commands are written from their documented interfaces and are
//! reported as unverified in `docs/FEATURE-MATRIX.md`.

use std::process::{Child, Command, Stdio};

/// The speech a menu command can start and stop.
///
/// A trait rather than a concrete process so the workspace's behaviour — which
/// text is read, what happens on a second Start, what Stop does when nothing is
/// speaking — is testable without making a sound.
pub trait SpeechEngine {
    /// Read `text` aloud, replacing anything already being spoken.
    ///
    /// `Err` carries a message for the status bar; the caller reports it rather
    /// than swallowing it, because a missing synthesizer is something the
    /// reader can act on.
    fn speak(&mut self, text: &str) -> Result<(), String>;

    /// Stop whatever is being spoken. Harmless when nothing is.
    fn stop(&mut self);

    /// Whether speech started by this engine is still running.
    fn is_speaking(&mut self) -> bool;
}

/// The platform's own speech command.
#[derive(Default)]
pub struct SystemSpeech {
    child: Option<Child>,
}

impl SystemSpeech {
    pub fn new() -> Self {
        Self::default()
    }

    /// The command and arguments that read `text` from standard input, or `None`
    /// on a platform without one.
    ///
    /// `text` is returned only for the platforms that take it as an argument;
    /// the others get it on stdin, which keeps an arbitrarily long document out
    /// of the process table and out of any command line another process can
    /// read.
    fn command(text: &str) -> Option<(Command, Option<&str>)> {
        if cfg!(target_os = "macos") {
            // `say` is part of macOS and speaks in the user's System Settings
            // voice. It reads stdin when no argument is given.
            let mut command = Command::new("say");
            command.stdin(Stdio::piped());
            return Some((command, None));
        }
        if cfg!(target_os = "windows") {
            // PowerShell is present on every supported Windows; `System.Speech`
            // is the SAPI synthesizer AppKit's counterpart would be.
            let script = "Add-Type -AssemblyName System.Speech; \
                 $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
                 $voice.Speak([Console]::In.ReadToEnd())";
            let mut command = Command::new("powershell");
            command
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .stdin(Stdio::piped());
            return Some((command, None));
        }
        if cfg!(any(target_os = "linux", target_os = "freebsd")) {
            // Speech Dispatcher's client. It takes the text as an argument
            // rather than on stdin, and `-w` keeps the process alive for as
            // long as the message is being spoken, which is what makes killing
            // it stop the speech.
            let mut command = Command::new("spd-say");
            command.args(["-w", "--", text]);
            return Some((command, Some(text)));
        }
        None
    }
}

impl SpeechEngine for SystemSpeech {
    fn speak(&mut self, text: &str) -> Result<(), String> {
        self.stop();
        let Some((mut command, _)) = Self::command(text) else {
            return Err(crate::localization::t(
                "Speaking needs a system speech command, which this platform does not provide",
            )
            .to_string());
        };
        let mut child = command.spawn().map_err(|error| {
            format!(
                "{}: {error}",
                crate::localization::t("Could not start speaking")
            )
        })?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write as _;
            // A broken pipe means the synthesizer exited before reading
            // everything (it was stopped, or it refused the voice). The child's
            // exit status is what the next `is_speaking` reports, so the write
            // error itself is not surfaced twice.
            let _ = stdin.write_all(text.as_bytes());
            let _ = stdin.flush();
        }
        self.child = Some(child);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn is_speaking(&mut self) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        match child.try_wait() {
            // Still running.
            Ok(None) => true,
            // Finished on its own, or could not be asked: either way nothing is
            // being spoken now, and holding the handle would only leak it.
            Ok(Some(_)) | Err(_) => {
                self.child = None;
                false
            }
        }
    }
}

impl Drop for SystemSpeech {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_platform_command_is_offered_on_every_supported_system() {
        let (command, argument) = SystemSpeech::command("hello").expect("a speech command");
        let program = command.get_program().to_string_lossy().to_string();
        if cfg!(target_os = "macos") {
            assert_eq!(program, "say");
            assert!(argument.is_none(), "macOS takes the text on stdin");
        } else if cfg!(target_os = "windows") {
            assert_eq!(program, "powershell");
            assert!(argument.is_none(), "Windows takes the text on stdin");
        } else {
            assert_eq!(program, "spd-say");
            assert_eq!(argument, Some("hello"), "Linux passes the text as argv");
        }
    }

    #[test]
    fn stopping_an_idle_engine_is_harmless() {
        let mut engine = SystemSpeech::default();
        engine.stop();
        assert!(!engine.is_speaking());
    }
}
