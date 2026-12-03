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
    // `--write-print-pdf <path>` lays a sample document out through AppKit's page
    // machinery and writes it, so the printing path can be verified from a test:
    // AppKit needs the real main thread, which a test harness is not, and this
    // process has one. It is a verification hook, not a feature — nothing in the
    // user interface reaches it.
    if let Some(index) = arguments
        .iter()
        .position(|argument| argument == "--write-print-pdf")
        && let Some(path) = arguments.get(index + 1)
    {
        match subtext_app::printing::write_pdf(
            "Printed line one\nPrinted line two\n",
            Some("Menlo"),
            12.0,
            std::path::Path::new(path),
        ) {
            Ok(()) => return,
            Err(error) => {
                eprintln!("subtext: {error}");
                std::process::exit(1);
            }
        }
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
    let launch = match subtext_app::command_line::read_standard_input(
        launch,
        std::io::stdin().is_terminal(),
        || std::io::read_to_string(std::io::stdin()),
    ) {
        Ok(launch) => launch,
        Err(error) => {
            // The script's own words for the case it handles, because a
            // pipeline written against CotEditor should read the same here. A
            // read that failed for another reason says so instead of blaming
            // the encoding.
            if error.kind() == std::io::ErrorKind::InvalidData {
                eprintln!("subtext: Standard input must be UTF-8 text.");
            } else {
                eprintln!("subtext: could not read standard input: {error}");
            }
            std::process::exit(1);
        }
    };
    // The script resolves symlinks and drops a file named twice before it
    // counts documents, because the document options are addressed by position.
    let launch = subtext_app::command_line::deduplicate(launch);
    subtext_app::run(launch);
}
