//! Tree-sitter highlighting.
//!
//! Twenty-one of CotEditor's seventy syntaxes have no `Regex/Highlights.json`
//! and take their colours from a tree-sitter query beside the bundle,
//! `queries/<Name>/highlights.scm`. (Two more, Plain Text and Git Ignore, have
//! neither and correctly show no colours.) SubText used to fall back to the
//! comment and string delimiters from `Edit.json` for those languages, so a
//! Rust or Python buffer showed keywords, types, numbers and functions in the
//! plain text colour — everything but comments and literals.
//!
//! The capture names in those queries are CotEditor's own token names —
//! `@keywords`, `@types`, `@commands.method` — which is why this module needs no
//! translation table: the first component is the token, and anything that is
//! not one of the ten (a `@name` used inside a `#eq?` predicate, say) is not a
//! colour.
//!
//! Two of CotEditor's steps are reproduced here, in its order:
//!
//! * **conflict resolution** — two patterns matching the same node give the
//!   same range, and the one declared later in the query wins;
//! * **painting** — the surviving captures are applied in document order, so a
//!   string inside a call keeps the string colour over the call's.

use std::ops::Range;

use tree_sitter::{Parser, Query, QueryCursor, StreamingIterator};

use crate::highlight::{HighlightToken, TokenSpan};
use crate::ts_outline::{self, Error};

/// Run a highlight query over `text`.
pub fn highlights(syntax: &str, text: &str, query_source: &str) -> Result<Vec<TokenSpan>, Error> {
    let Some(language) = ts_outline::language(syntax) else {
        return Ok(Vec::new());
    };
    let mut parser = Parser::new();
    parser.set_language(&language).map_err(Error::Language)?;
    let Some(tree) = parser.parse(text, None) else {
        return Ok(Vec::new());
    };
    let query = Query::new(&language, query_source).map_err(Error::Query)?;

    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut found: Vec<Capture> = Vec::new();
    let mut matches = cursor.matches(&query, tree.root_node(), text.as_bytes());
    while let Some(matched) = matches.next() {
        for capture in matched.captures {
            let Some(name) = names.get(capture.index as usize) else {
                continue;
            };
            let Some(token) = token_for(name) else {
                continue;
            };
            found.push(Capture {
                range: capture.node.start_byte()..capture.node.end_byte(),
                token,
                pattern: matched.pattern_index,
            });
        }
    }

    // CotEditor sorts captures by location and then by length before painting
    // them, and resolves two captures of the same node by keeping the one from
    // the later pattern.
    found.sort_by_key(|capture| {
        (
            capture.range.start,
            capture.range.end - capture.range.start,
            capture.pattern,
        )
    });
    let mut resolved: Vec<Capture> = Vec::with_capacity(found.len());
    for capture in found {
        match resolved.last_mut() {
            Some(last) if last.range == capture.range => {
                if capture.pattern > last.pattern {
                    *last = capture;
                }
            }
            _ => resolved.push(capture),
        }
    }

    Ok(paint(text.len(), &resolved))
}

/// One capture that names a token.
struct Capture {
    range: Range<usize>,
    token: HighlightToken,
    /// Which pattern in the query produced it. A later pattern is the more
    /// specific one, which is what makes `(#eq? …)`-guarded rules win over the
    /// general rule above them.
    pattern: usize,
}

/// The token a capture name stands for.
///
/// `@commands.method` is a command: the suffix narrows the *pattern*, not the
/// colour, and CotEditor reads only the first component. A name that is not one
/// of the ten token names — `@name`, `@pkg`, `@_env` — is a helper for a
/// predicate and has no colour of its own.
fn token_for(name: &str) -> Option<HighlightToken> {
    HighlightToken::from_key(name.split('.').next()?)
}

/// Paint the captures over the buffer and return the resulting runs.
///
/// Painting rather than merging is what makes nesting come out right: captures
/// arrive in document order, so a later one overwrites the earlier one's bytes,
/// and a capture that starts later is a node inside the earlier one.
fn paint(length: usize, captures: &[Capture]) -> Vec<TokenSpan> {
    let mut painted: Vec<Option<HighlightToken>> = vec![None; length];
    for capture in captures {
        let end = capture.range.end.min(length);
        if capture.range.start >= end {
            continue;
        }
        painted[capture.range.start..end].fill(Some(capture.token));
    }

    let mut spans = Vec::new();
    let mut index = 0;
    while index < painted.len() {
        let Some(token) = painted[index] else {
            index += 1;
            continue;
        };
        let start = index;
        while index < painted.len() && painted[index] == Some(token) {
            index += 1;
        }
        spans.push(TokenSpan {
            range: start..index,
            token,
        });
    }
    spans
}

/// A syntax's embedded-language queries and the child highlight queries they
/// need. Built once per highlighter from the syntax's query bundle.
#[derive(Debug, Clone)]
pub struct InjectionSet {
    /// The `injections.scm` source.
    pub query: String,
    /// `(language id, syntax name, highlights.scm)` for every embedded language
    /// a bundled injection names.
    pub children: Vec<(String, String, String)>,
}

/// The syntax that an injection's `injection.language` id names.
pub fn injection_syntax_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "javascript" | "js" | "jsx" => "JavaScript",
        "typescript" | "ts" | "tsx" => "TypeScript",
        "css" => "CSS",
        "html" => "HTML",
        "bash" | "sh" | "shell" => "Bash",
        "rust" => "Rust",
        _ => return None,
    })
}

/// Build the injection set for a syntax, or `None` when it has no
/// `injections.scm` or none of its languages has a highlight query here.
pub fn build_injection_set(syntax: &crate::syntax::Syntax) -> Option<InjectionSet> {
    let query = syntax.injection_query()?;
    let mut children = Vec::new();
    for id in ["javascript", "typescript", "css", "html", "bash", "rust"] {
        if let Some(name) = injection_syntax_name(id)
            && let Some(child_query) = syntax.highlight_query_for(name)
        {
            children.push((id.to_string(), name.to_string(), child_query));
        }
    }
    if children.is_empty() {
        return None;
    }
    Some(InjectionSet { query, children })
}

/// Highlights a buffer, then overlays the colours of any embedded languages its
/// `injections.scm` names (HTML `<script>`/`<style>`, Makefile recipes, Rust
/// macro bodies). Injected spans win over the parent's.
pub fn highlights_with_injections(
    syntax: &str,
    text: &str,
    query_source: &str,
    injections: &InjectionSet,
) -> Result<Vec<TokenSpan>, Error> {
    let base = highlights(syntax, text, query_source)?;
    if injections.query.is_empty() || injections.children.is_empty() {
        return Ok(base);
    }
    let Some(language) = ts_outline::language(syntax) else {
        return Ok(base);
    };
    // A broken injection query must not take the parent's colours down with it.
    let Ok(injection_query) = Query::new(&language, &injections.query) else {
        return Ok(base);
    };
    let Some(content_index) = injection_query
        .capture_names()
        .iter()
        .position(|name| *name == "injection.content")
    else {
        return Ok(base);
    };
    let mut parser = Parser::new();
    if parser.set_language(&language).is_err() {
        return Ok(base);
    }
    let Some(tree) = parser.parse(text, None) else {
        return Ok(base);
    };

    let mut cursor = QueryCursor::new();
    let mut child_spans: Vec<TokenSpan> = Vec::new();
    // PHP's `(#set! injection.combined)` asks that all its text nodes be parsed
    // as one document, so HTML split across `<?php ?>` blocks reads together.
    let mut combined: std::collections::BTreeMap<String, Vec<Range<usize>>> =
        std::collections::BTreeMap::new();
    let mut matches = cursor.matches(&injection_query, tree.root_node(), text.as_bytes());
    while let Some(matched) = matches.next() {
        let properties = injection_query.property_settings(matched.pattern_index);
        let Some(id) = properties
            .iter()
            .find(|property| property.key.as_ref() == "injection.language")
            .and_then(|property| property.value.as_deref())
        else {
            continue;
        };
        let Some(child) = injections
            .children
            .iter()
            .find(|(child_id, _, _)| child_id == id)
        else {
            continue;
        };
        let Some(capture) = matched
            .captures
            .iter()
            .find(|capture| capture.index as usize == content_index)
        else {
            continue;
        };
        let range = capture.node.start_byte()..capture.node.end_byte();
        if range.start >= range.end || range.end > text.len() {
            continue;
        }
        if properties
            .iter()
            .any(|property| property.key.as_ref() == "injection.combined")
        {
            combined.entry(child.1.clone()).or_default().push(range);
            continue;
        }
        if let Ok(spans) = highlights(&child.1, &text[range.clone()], &child.2) {
            for span in spans {
                child_spans.push(TokenSpan {
                    range: range.start + span.range.start..range.start + span.range.end,
                    token: span.token,
                });
            }
        }
    }

    for (child_name, mut ranges) in combined {
        let Some((_, _, child_query)) = injections
            .children
            .iter()
            .find(|(_, name, _)| name == &child_name)
        else {
            continue;
        };
        ranges.sort_by_key(|range| range.start);
        let mut buffer = String::new();
        // (combined_start, original_start, len) for each piece of the buffer.
        let mut pieces: Vec<(usize, usize, usize)> = Vec::new();
        let mut combined_start = 0;
        for range in &ranges {
            let sub = &text[range.clone()];
            pieces.push((combined_start, range.start, sub.len()));
            buffer.push_str(sub);
            combined_start += sub.len();
        }
        if let Ok(spans) = highlights(&child_name, &buffer, child_query) {
            for span in spans {
                for (cstart, ostart, len) in &pieces {
                    let start = span.range.start.max(*cstart);
                    let end = span.range.end.min(*cstart + *len);
                    if start < end {
                        child_spans.push(TokenSpan {
                            range: ostart + (start - *cstart)..ostart + (end - *cstart),
                            token: span.token,
                        });
                    }
                }
            }
        }
    }

    Ok(overlay(base, child_spans))
}

/// Put `top` over `base`, dropping the base bytes the injected spans cover.
fn overlay(base: Vec<TokenSpan>, mut top: Vec<TokenSpan>) -> Vec<TokenSpan> {
    if top.is_empty() {
        return base;
    }
    top.sort_by_key(|span| (span.range.start, span.range.end));
    let mut out: Vec<TokenSpan> = Vec::new();
    for span in base {
        let mut cursor = span.range.start;
        for cover in &top {
            if cover.range.end <= cursor {
                continue;
            }
            if cover.range.start >= span.range.end {
                break;
            }
            let cut = cover.range.start.max(cursor);
            if cut > cursor {
                out.push(TokenSpan {
                    range: cursor..cut,
                    token: span.token,
                });
            }
            cursor = cursor.max(cover.range.end.min(span.range.end));
            if cursor >= span.range.end {
                break;
            }
        }
        if cursor < span.range.end {
            out.push(TokenSpan {
                range: cursor..span.range.end,
                token: span.token,
            });
        }
    }
    out.extend(top);
    out.sort_by_key(|span| (span.range.start, span.range.end));
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    fn query(syntax: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../resources/queries")
            .join(syntax)
            .join("highlights.scm");
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
    }

    /// The text of every span with a given token, in order.
    fn text_with(text: &str, spans: &[TokenSpan], token: HighlightToken) -> Vec<String> {
        spans
            .iter()
            .filter(|span| span.token == token)
            .map(|span| text[span.range.clone()].to_string())
            .collect()
    }

    fn spans(syntax: &str, text: &str) -> Vec<TokenSpan> {
        highlights(syntax, text, &query(syntax)).unwrap_or_else(|error| panic!("{syntax}: {error}"))
    }

    #[test]
    fn injected_javascript_is_coloured_inside_html_script() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/syntaxes");
        let manager = crate::SyntaxManager::load_from_directory(&dir).expect("syntax bundles");
        let html = manager.by_name("HTML").expect("HTML syntax");
        let set = build_injection_set(html).expect("HTML injections");
        let text = "<script>let x = 1;</script>";
        let spans =
            highlights_with_injections("HTML", text, &query("HTML"), &set).expect("highlights");
        let keywords = text_with(text, &spans, HighlightToken::Keywords);
        assert!(
            keywords.iter().any(|word| word == "let"),
            "the JavaScript keyword should be coloured inside <script>: {keywords:?}"
        );
        assert_eq!(text_with(text, &spans, HighlightToken::Numbers), ["1"]);
        // The overlay keeps the result a clean tiling.
        for pair in spans.windows(2) {
            assert!(pair[0].range.end <= pair[1].range.start);
        }
    }

    #[test]
    fn every_bundled_injection_query_parses() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/queries");
        let mut checked = 0;
        for entry in std::fs::read_dir(&root).expect("queries/") {
            let directory = entry.expect("entry").path();
            let name = directory
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            if !directory.join("injections.scm").is_file() {
                continue;
            }
            let source = std::fs::read_to_string(directory.join("injections.scm")).expect("query");
            let language = ts_outline::language(&name)
                .unwrap_or_else(|| panic!("{name} has an injections.scm but no grammar mapped"));
            Query::new(&language, &source).unwrap_or_else(|error| panic!("{name}: {error}"));
            checked += 1;
        }
        assert_eq!(checked, 4, "expected four bundled injection queries");
    }

    #[test]
    fn bundled_injections_build_a_child_set() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/syntaxes");
        let manager = crate::SyntaxManager::load_from_directory(&dir).expect("syntax bundles");
        for name in ["HTML", "PHP", "Rust", "Makefile"] {
            let syntax = manager.by_name(name).expect(name);
            assert!(
                build_injection_set(syntax).is_some(),
                "{name} should build an injection set"
            );
        }
    }

    #[test]
    fn php_combined_injections_stay_well_formed() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/syntaxes");
        let manager = crate::SyntaxManager::load_from_directory(&dir).expect("syntax bundles");
        let php = manager.by_name("PHP").expect("PHP syntax");
        let set = build_injection_set(php).expect("PHP injections");
        // HTML split around PHP blocks exercises the `injection.combined` path.
        let text = "<div class=\"<?php echo $x; ?>\">hi</div>\n<?php echo 1; ?>\n";
        let spans =
            highlights_with_injections("PHP", text, &query("PHP"), &set).expect("highlights");
        for pair in spans.windows(2) {
            assert!(
                pair[0].range.end <= pair[1].range.start,
                "combined spans overlap: {:?} {:?}",
                pair[0].range,
                pair[1].range
            );
        }
        assert!(
            !text_with(text, &spans, HighlightToken::Keywords).is_empty(),
            "PHP keywords should still be coloured"
        );
    }

    #[test]
    fn overlay_removes_covered_parent_bytes() {
        let base = vec![TokenSpan {
            range: 0..10,
            token: HighlightToken::Strings,
        }];
        let top = vec![TokenSpan {
            range: 3..5,
            token: HighlightToken::Keywords,
        }];
        let out = overlay(base, top);
        let shape: Vec<(std::ops::Range<usize>, HighlightToken)> = out
            .into_iter()
            .map(|span| (span.range, span.token))
            .collect();
        assert_eq!(
            shape,
            vec![
                (0..3, HighlightToken::Strings),
                (3..5, HighlightToken::Keywords),
                (5..10, HighlightToken::Strings),
            ]
        );
    }

    #[test]
    fn a_rust_file_gets_its_keywords_types_and_strings() {
        let text = "fn main() {\n    let x: u32 = 1;\n    let s = \"hi\";\n    // note\n}\n";
        let spans = spans("Rust", text);

        assert_eq!(
            text_with(text, &spans, HighlightToken::Keywords),
            ["fn", "let", "let"]
        );
        assert_eq!(text_with(text, &spans, HighlightToken::Types), ["u32"]);
        assert_eq!(text_with(text, &spans, HighlightToken::Strings), ["\"hi\""]);
        assert_eq!(
            text_with(text, &spans, HighlightToken::Comments),
            ["// note"]
        );
        assert_eq!(text_with(text, &spans, HighlightToken::Numbers), ["1"]);
    }

    /// The spans tile without overlapping, which is what the editor's renderer
    /// needs: every byte is either in exactly one span or in none.
    #[test]
    fn the_spans_do_not_overlap() {
        let text = "fn main() {\n    let s = \"a // not a comment\";\n}\n";
        let spans = spans("Rust", text);
        for pair in spans.windows(2) {
            assert!(
                pair[0].range.end <= pair[1].range.start,
                "overlapping spans: {:?} and {:?}",
                pair[0].range,
                pair[1].range
            );
        }
        // The `//` inside the string stays a string.
        assert_eq!(
            text_with(text, &spans, HighlightToken::Comments),
            Vec::<String>::new()
        );
        assert_eq!(
            text_with(text, &spans, HighlightToken::Strings),
            ["\"a // not a comment\""]
        );
    }

    #[test]
    fn a_dotted_capture_name_is_its_first_component() {
        assert_eq!(token_for("commands.method"), Some(HighlightToken::Commands));
        assert_eq!(
            token_for("variables.builtin"),
            Some(HighlightToken::Variables)
        );
        // A helper capture for a predicate has no colour.
        assert_eq!(token_for("name"), None);
        assert_eq!(token_for("_env"), None);
    }

    #[test]
    fn a_later_pattern_wins_on_the_same_node() {
        // Two patterns capture the same identifier; the second one is the
        // specific rule, and CotEditor keeps it.
        let text = "abc\n";
        let source = "(identifier) @variables\n(identifier) @types\n";
        let language = ts_outline::language("Rust").expect("grammar");
        let mut parser = Parser::new();
        parser.set_language(&language).expect("language");
        let tree = parser.parse(text, None).expect("parse");
        let query = Query::new(&language, source).expect("query");
        let names = query.capture_names();
        let mut cursor = QueryCursor::new();
        let mut found = Vec::new();
        let mut matches = cursor.matches(&query, tree.root_node(), text.as_bytes());
        while let Some(matched) = matches.next() {
            for capture in matched.captures {
                let name = names[capture.index as usize];
                if let Some(token) = token_for(name) {
                    found.push(Capture {
                        range: capture.node.start_byte()..capture.node.end_byte(),
                        token,
                        pattern: matched.pattern_index,
                    });
                }
            }
        }
        found.sort_by_key(|capture| {
            (
                capture.range.start,
                capture.range.end - capture.range.start,
                capture.pattern,
            )
        });
        let mut resolved: Vec<Capture> = Vec::new();
        for capture in found {
            match resolved.last_mut() {
                Some(last) if last.range == capture.range => {
                    if capture.pattern > last.pattern {
                        *last = capture;
                    }
                }
                _ => resolved.push(capture),
            }
        }
        let spans = paint(text.len(), &resolved);
        assert_eq!(
            spans,
            [TokenSpan {
                range: 0..3,
                token: HighlightToken::Types
            }]
        );
    }

    /// Every bundled highlight query parses against its grammar.
    ///
    /// The same gate the outline has, for the same reason: a node type the
    /// grammar no longer has makes `Query::new` fail, and a failed query is an
    /// unhighlighted buffer with no message.
    #[test]
    fn every_bundled_highlight_query_parses() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/queries");
        let mut checked = 0;
        for entry in std::fs::read_dir(&root).expect("queries/") {
            let directory = entry.expect("entry").path();
            let name = directory
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            if !directory.join("highlights.scm").is_file() {
                continue;
            }
            let source = std::fs::read_to_string(directory.join("highlights.scm")).expect("query");
            // Two queries cannot run against the grammars this build carries:
            //
            // * SQL's needs node types the published grammar lacks — the same
            //   exception the outline gate names;
            // * Kotlin's was written for `fwcd/tree-sitter-kotlin`, which is
            //   only published for the tree-sitter 0.20 API; the alternatives
            //   (`-sg`, `-ng`) rename the nodes the query asks for
            //   (`type_identifier`, `break`).
            //
            // Both are listed rather than skipped, so the day a grammar catches
            // up the test fails and says so.
            const NOT_YET: [&str; 0] = [];
            // Without a grammar the query would "parse" against nothing and
            // this gate would pass on an empty result — which is how LaTeX's
            // highlight query once shipped unread. The grammar must exist
            // before the query is worth checking.
            assert!(
                ts_outline::language(&name).is_some(),
                "{name} has a highlights.scm but no grammar mapped"
            );
            let result = highlights(&name, "", &source);
            if NOT_YET.contains(&name.as_str()) {
                assert!(result.is_err(), "{name} parses now — wire it up");
                continue;
            }
            result.unwrap_or_else(|error| panic!("{name}: {error}"));
            checked += 1;
        }
        assert_eq!(
            checked, 21,
            "expected twenty-one parsable highlight queries"
        );
    }
}
