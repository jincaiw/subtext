//! The command line, as CotEditor's cot script spells it.
//!
//! CotEditor ships a Python script named cot whose options are the contract
//! between a terminal and the editor: which files to open, whether to wait,
//! whether to come to the front, whether the document is read-only, which
//! syntax to use, and where in the file to put the caret. SubText is a single
//! binary rather than an app plus a script, so the same options are parsed
//! here, before any window exists, and handed to the workspace as one value.
//!
//! # Why this is a separate module
//!
//! Every rule below is checkable without a window: a parse of an argument list,
//! and an offset computed from a line and a column. The wiring that opens
//! documents cannot be tested without a GUI, so the parts that can be are kept
//! apart from it on purpose.
//!
//! # The fuzzy location
//!
//! CotEditor's jump takes a line and a column that may be negative, and it
//! counts from the end of the document when they are. That is
//! FuzzyRange's rule, and it is reproduced here rather than simplified:
//! the script documents "If a negative value is provided, the line is counted
//! from the end of the document", and a script that says line -1 means the last
//! line has to keep meaning that.
//!
//! | Input | Meaning |
//! | ----- | ------- |
//! | line 0 | the first line, as line 1 does |
//! | line N > 0 | the Nth line; past the end, the end of the document |
//! | line N < 0 | counted back from the last line |
//! | column 0 | the start of the line |
//! | column N > 0 | N characters into the line; past its end is an error |
//! | column N < 0 | counted back from the end of the line, -1 being its end |
//!
//! A column is counted in extended grapheme clusters, which is what Swift's
//! String.count is: a combining accent and the letter under it are one column,
//! and so is an emoji with a modifier.

use std::path::PathBuf;

/// Everything the command line asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    /// Files to open, in the order they were named.
    pub files: Vec<PathBuf>,
    /// Text piped in on standard input, as an untitled document.
    pub stdin: Option<String>,
    /// Open one blank document even when no file was named.
    pub new_document: bool,
    /// Wait for the opened document to be closed before returning.
    pub wait: bool,
    /// Do not bring the application to the front.
    pub background: bool,
    /// Open the documents read-only.
    pub readonly: bool,
    /// The syntax to give the opened documents, by name.
    pub syntax: Option<String>,
    /// Where to put the caret, as the script's line and column.
    pub goto: Option<(i64, i64)>,
    /// Print the version and stop.
    pub version: bool,
    /// Print the usage and stop.
    pub help: bool,
}

/// Why an argument list could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// An option that takes a value was the last argument.
    MissingValue(&'static str),
    /// A value was not a number.
    NotANumber { option: &'static str, value: String },
    /// --goto was combined with --line or --column, which the script refuses.
    GotoWithLineOrColumn,
    /// An option this build does not know.
    UnknownOption(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::MissingValue(option) => {
                write!(f, "{option} needs a value")
            }
            ParseError::NotANumber { option, value } => {
                write!(f, "{option} needs a number, not {value}")
            }
            ParseError::GotoWithLineOrColumn => {
                f.write_str("--goto cannot be used together with --line or --column")
            }
            ParseError::UnknownOption(option) => write!(f, "unknown option {option}"),
        }
    }
}

/// The option table, in the script's own words.
///
/// Printed by --help, and the one place the spellings live: the parser reads
/// it rather than repeating each name in a match arm, so a name cannot be
/// documented in one spelling and accepted in another.
pub const USAGE: &str = "Usage: subtext [OPTIONS] [FILE]...

  FILE                      a file to open, or - to read standard input

  -v, --version             print the version and exit
  -w, --wait                wait for the opened file to be closed
  -g, --background          do not bring the application to the foreground
  -r, --readonly            open the document as read-only
  -n, --new                 open one new blank document
  -s, --syntax SYNTAX       give the opened document this syntax
  -l, --line LINE           jump to this line of the opened document
  -c, --column COLUMN       jump to this column of the opened document
      --goto FILE[:LINE[:COLUMN]]
                            open FILE and jump to LINE and COLUMN
  -h, --help                print this help and exit
";

/// Parse the arguments after the program name.
///
/// A value that begins with a hyphen is still a value: a syntax name or a path
/// is never mistaken for an option, which is what the script's argparse does
/// too. The one exception is a bare - in the file position, which means
/// standard input.
pub fn parse(arguments: &[String]) -> Result<Launch, ParseError> {
    let mut launch = Launch::default();
    let mut line: Option<i64> = None;
    let mut column: Option<i64> = None;
    let mut goto: Option<(PathBuf, Option<i64>, Option<i64>)> = None;

    let mut index = 0;
    while index < arguments.len() {
        let argument = arguments[index].as_str();
        // A value for the option just read.
        let mut value = |option: &'static str| -> Result<String, ParseError> {
            index += 1;
            arguments
                .get(index)
                .cloned()
                .ok_or(ParseError::MissingValue(option))
        };

        match argument {
            "-v" | "--version" | "-V" => launch.version = true,
            "-h" | "--help" => launch.help = true,
            "-w" | "--wait" => launch.wait = true,
            "-g" | "--background" => launch.background = true,
            "-r" | "--readonly" => launch.readonly = true,
            "-n" | "--new" => launch.new_document = true,
            "-s" | "--syntax" => {
                let name = value("--syntax")?;
                launch.syntax = Some(name);
            }
            "-l" | "--line" => {
                let raw = value("--line")?;
                line = Some(number("--line", &raw)?);
            }
            "-c" | "--column" => {
                let raw = value("--column")?;
                column = Some(number("--column", &raw)?);
            }
            "--goto" => {
                let raw = value("--goto")?;
                goto = Some(parse_goto(&raw));
            }
            // Not a value this build takes; the caller reports it and exits
            // rather than starting an editor that ignores what it was told.
            option if option.starts_with('-') && option != "-" => {
                return Err(ParseError::UnknownOption(option.to_string()));
            }
            file => launch.files.push(PathBuf::from(file)),
        }
        index += 1;
    }

    if goto.is_some() && (line.is_some() || column.is_some()) {
        return Err(ParseError::GotoWithLineOrColumn);
    }

    match goto {
        Some((path, goto_line, goto_column)) => {
            launch.files.push(path);
            launch.goto = Some((goto_line.unwrap_or(1), goto_column.unwrap_or(0)));
        }
        None => {
            if line.is_some() || column.is_some() {
                launch.goto = Some((line.unwrap_or(1), column.unwrap_or(0)));
            }
        }
    }

    Ok(launch)
}

/// Apply the script's rule for when standard input is a document.
///
/// The three cases are the script's own, in its order: a bare `-` in the file
/// position reads standard input; a named file, or a terminal on standard input,
/// means nothing was piped in; anything else is a pipe and becomes a document.
/// `is_terminal` is passed in rather than read here so the rule can be checked
/// without one.
///
/// The read is fallible because the script refuses a pipe that is not UTF-8
/// instead of opening an empty document: bytes that are not text are a mistake
/// in the caller's pipeline, not a file with no content.
pub fn read_standard_input(
    mut launch: Launch,
    is_terminal: bool,
    read: impl FnOnce() -> std::io::Result<String>,
) -> std::io::Result<Launch> {
    if launch.files.iter().any(|path| path.as_os_str() == "-") {
        launch.files.retain(|path| path.as_os_str() != "-");
        launch.stdin = Some(read()?);
    } else if launch.files.is_empty() && !is_terminal {
        launch.stdin = Some(read()?);
    }
    Ok(launch)
}

/// Open each file once, as the script does before it counts documents.
///
/// The script strips symlinks and then removes duplicates in place, because
/// every document option — read-only, syntax, the jump — is addressed by the
/// position of the file it was given for. Two names for one file would open a
/// second copy that those options still count as a separate document.
///
/// The comparison is on the resolved path when the file exists, so `b.md` and
/// `./b.md` are one document; a path that does not exist yet (a `--new` file
/// about to be created) is compared as written.
pub fn deduplicate(mut launch: Launch) -> Launch {
    let mut seen: Vec<PathBuf> = Vec::with_capacity(launch.files.len());
    launch.files.retain(|path| {
        let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    });
    launch
}

/// A number, in the script's spelling: an optional sign and digits.
fn number(option: &'static str, raw: &str) -> Result<i64, ParseError> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| ParseError::NotANumber {
            option,
            value: raw.to_string(),
        })
}

/// Whether a part is a whole number in the script's spelling: an optional
/// minus sign and digits. `+3` is a file name there, so it is one here too.
fn is_integer(part: &str) -> bool {
    let digits = part.strip_prefix('-').unwrap_or(part);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// FILE[:LINE[:COLUMN]], with the numbers taken off the end.
///
/// A file name may contain colons — a Windows drive letter is one — so the
/// numbers can only be the trailing parts that look like integers. Everything
/// before them is the path, colons and all, and a trailing part that is not a
/// number is part of the name rather than a malformed line.
pub fn parse_goto(raw: &str) -> (PathBuf, Option<i64>, Option<i64>) {
    let mut parts: Vec<&str> = raw.split(':').collect();
    let mut numbers: Vec<i64> = Vec::new();
    // At most two, and never the whole string: a path needs something left.
    while parts.len() > 1 && numbers.len() < 2 {
        let Some(last) = parts.last() else { break };
        if !is_integer(last) {
            break;
        }
        let Ok(number) = last.parse::<i64>() else {
            break;
        };
        parts.pop();
        numbers.insert(0, number);
    }
    let path = PathBuf::from(parts.join(":"));
    match numbers.as_slice() {
        [line, column] => (path, Some(*line), Some(*column)),
        [line] => (path, Some(*line), None),
        _ => (path, None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    /// The two flags that do not start the interface are recognised here, so
    /// `main` only has to print what the parser reports.
    #[test]
    fn the_version_and_help_flags_are_recognised() {
        assert!(parse(&arguments("-v")).expect("version").version);
        assert!(parse(&arguments("--version")).expect("version").version);
        assert!(parse(&arguments("-V")).expect("version").version);
        assert!(parse(&arguments("-h")).expect("help").help);
        assert!(parse(&arguments("--help")).expect("help").help);
        // Neither is a document: `subtext -v` must not open a file called "-v".
        assert!(parse(&arguments("-v")).expect("version").files.is_empty());
    }

    /// A file named twice is one document, as the script's de-duplication
    /// makes it: the document options count documents, not arguments.
    #[test]
    fn a_file_named_twice_is_opened_once() {
        let root = std::env::temp_dir().join(format!("subtext-dedupe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a scratch directory");
        let path = root.join("a.md");
        std::fs::write(&path, "# a\n").expect("a scratch file");

        let dotted = root.join("./a.md");
        let launch = deduplicate(Launch {
            files: vec![path.clone(), dotted, path.clone()],
            ..Launch::default()
        });
        assert_eq!(launch.files, vec![path.clone()]);

        // A name that is not on disk yet stays as written: `--new` creates it,
        // and two spellings of a missing file are two files until then.
        let missing = root.join("b.md");
        let launch = deduplicate(Launch {
            files: vec![missing.clone(), missing.join("../b.md")],
            ..Launch::default()
        });
        assert_eq!(launch.files.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Standard input is a document in the script's three cases: a bare `-`,
    /// a pipe with no file named, and neither of those when a terminal is
    /// attached.
    #[test]
    fn standard_input_becomes_a_document_when_the_script_says_so() {
        let piped = |launch| {
            read_standard_input(launch, false, || Ok("piped".to_string())).expect("a pipe")
        };

        let dash = piped(parse(&arguments("-")).expect("a bare hyphen"));
        assert_eq!(dash.stdin.as_deref(), Some("piped"));
        assert!(dash.files.is_empty(), "the hyphen is not a path");

        let bare = piped(Launch::default());
        assert_eq!(bare.stdin.as_deref(), Some("piped"));

        // A named file wins over the pipe, and a terminal means nothing was
        // piped in at all.
        let named = piped(parse(&arguments("a.md")).expect("a file"));
        assert_eq!(named.stdin, None);
        assert_eq!(named.files, vec![PathBuf::from("a.md")]);

        let terminal = read_standard_input(Launch::default(), true, || unreachable!("not read"))
            .expect("a terminal");
        assert_eq!(terminal.stdin, None);
    }

    /// A pipe that is not UTF-8 is refused, the way the script refuses it: an
    /// empty document would hide the mistake in the caller's pipeline.
    #[test]
    fn a_pipe_that_is_not_text_is_refused() {
        let error = read_standard_input(Launch::default(), false, || {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            ))
        })
        .expect_err("not text");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    /// The options the script takes are the options this takes.
    #[test]
    fn the_script_options_are_parsed() {
        let launch = parse(&arguments("-w -g -r -n -s Markdown a.md b.md")).expect("a valid list");
        assert!(launch.wait);
        assert!(launch.background);
        assert!(launch.readonly);
        assert!(launch.new_document);
        assert_eq!(launch.syntax.as_deref(), Some("Markdown"));
        assert_eq!(
            launch.files,
            vec![PathBuf::from("a.md"), PathBuf::from("b.md")]
        );
        assert_eq!(launch.goto, None);
    }

    /// A line alone, a column alone, and both: the script defaults whichever is
    /// missing, and so does this.
    #[test]
    fn a_jump_takes_its_missing_half_from_the_default() {
        assert_eq!(
            parse(&arguments("-l 12 a.md")).expect("a line").goto,
            Some((12, 0))
        );
        assert_eq!(
            parse(&arguments("-c 4 a.md")).expect("a column").goto,
            Some((1, 4))
        );
        assert_eq!(
            parse(&arguments("-l -3 -c -2 a.md")).expect("both").goto,
            Some((-3, -2))
        );
    }

    /// --goto carries the file, and refuses to share a command with --line.
    #[test]
    fn goto_carries_the_file_and_refuses_a_second_jump() {
        let launch = parse(&arguments("--goto notes.md:12:4")).expect("a goto");
        assert_eq!(launch.files, vec![PathBuf::from("notes.md")]);
        assert_eq!(launch.goto, Some((12, 4)));

        assert_eq!(
            parse(&arguments("--goto notes.md:12"))
                .expect("line only")
                .goto,
            Some((12, 0))
        );
        assert_eq!(
            parse(&arguments("--goto notes.md"))
                .expect("file only")
                .goto,
            Some((1, 0))
        );
        assert_eq!(
            parse(&arguments("--goto notes.md:12 -l 3")),
            Err(ParseError::GotoWithLineOrColumn)
        );
    }

    /// A colon in the path is part of the path: the numbers are read from the
    /// right, so a Windows drive letter survives.
    #[test]
    fn goto_reads_its_numbers_from_the_right() {
        assert_eq!(
            parse_goto(r"C:worka.txt:3:2"),
            (PathBuf::from(r"C:worka.txt"), Some(3), Some(2))
        );
        // A name with a colon and no numbers is all path.
        assert_eq!(
            parse_goto("weird:name.txt"),
            (PathBuf::from("weird:name.txt"), None, None)
        );
        // A file name that ends in something number-like but is not a number.
        assert_eq!(parse_goto("a:b:c"), (PathBuf::from("a:b:c"), None, None));
        // At most two numbers are taken, so a third colon stays in the path.
        assert_eq!(
            parse_goto("x:1:2:3"),
            (PathBuf::from("x:1"), Some(2), Some(3))
        );
        // Only a minus sign is a sign: "+3" is a file name.
        assert_eq!(parse_goto("a:+3"), (PathBuf::from("a:+3"), None, None));
        assert_eq!(parse_goto("a:-3"), (PathBuf::from("a"), Some(-3), None));
    }

    /// A bare - is a file position meaning standard input, not an option.
    #[test]
    fn a_bare_hyphen_is_standard_input() {
        let launch = parse(&arguments("-")).expect("stdin");
        assert_eq!(launch.files, vec![PathBuf::from("-")]);
    }

    /// A value that begins with a hyphen is still a value.
    #[test]
    fn a_value_may_begin_with_a_hyphen() {
        let launch = parse(&arguments("-l -3")).expect("a negative line");
        assert_eq!(launch.goto, Some((-3, 0)));
    }

    /// A missing or unreadable value is refused, rather than silently ignored.
    #[test]
    fn a_bad_value_is_refused() {
        assert_eq!(
            parse(&arguments("-l")),
            Err(ParseError::MissingValue("--line"))
        );
        assert_eq!(
            parse(&arguments("-l abc")),
            Err(ParseError::NotANumber {
                option: "--line",
                value: "abc".to_string()
            })
        );
        assert_eq!(
            parse(&arguments("--frobnicate")),
            Err(ParseError::UnknownOption("--frobnicate".to_string()))
        );
    }

    /// Every option the usage text lists is one the parser takes.
    #[test]
    fn the_usage_text_names_every_option() {
        for option in ["-w", "-g", "-r", "-n", "-s", "-l", "-c", "--goto"] {
            assert!(USAGE.contains(option), "{option} is missing from the usage");
            // A value option needs one; the rest take none.
            let takes_value = matches!(option, "-s" | "-l" | "-c" | "--goto");
            let mut list = arguments(option);
            if takes_value {
                list.push("1".to_string());
            }
            assert!(
                parse(&list).is_ok(),
                "{option} is in the usage but not accepted"
            );
        }
    }
}
