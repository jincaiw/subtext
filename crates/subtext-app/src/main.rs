//! The SubText binary.
//!
//! Everything lives in the library so the same code can be reached by tests
//! and by the `subtext` command.

// A release build is a GUI application on Windows: without this the binary is
// linked as a console program and every launch from Explorer opens a terminal
// window beside the editor. Debug builds keep the console, which is where
// `env_logger` and panics go on that platform.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::IsTerminal;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // `--diagnose` starts the editor exactly as a desktop launch would, but
    // names the display environment, the system and the log file first, and
    // keeps the window-open failure in the terminal instead of a dialog. It
    // is the command to ask a user for when the icon produces no window. It is
    // checked ahead of the parser because it is ours, not the script's.
    if arguments.iter().any(|argument| argument == "--diagnose") {
        subtext_app::diagnose();
        return;
    }
    let launch = match subtext_app::command_line::parse(&arguments) {
        Ok(launch) => launch,
        Err(error) => {
            eprintln!("subtext: {error}");
            eprintln!();
            eprint!("{}", subtext_app::command_line::USAGE);
            std::process::exit(2);
        }
    };
    // `--version` separates "the binary cannot start" from "the window cannot
    // open": a desktop launcher shows neither, a terminal shows both. It is
    // also what the Linux troubleshooting section asks a user to run first,
    // because a missing glibc stops the loader before a single line of this
    // program runs.
    if launch.version {
        println!("SubText {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if launch.help {
        print!("{}", subtext_app::command_line::USAGE);
        return;
    }
    // A pipe is a document too: `echo text | subtext` opens it, and so does
    // `subtext -`. The rule is the script's, so it lives beside the parser.
    let launch = subtext_app::command_line::read_standard_input(
        launch,
        std::io::stdin().is_terminal(),
        || std::io::read_to_string(std::io::stdin()).unwrap_or_default(),
    );
    subtext_app::run(launch);
}
