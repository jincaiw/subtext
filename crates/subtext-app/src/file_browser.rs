//! The *File Browser* sidebar pane — CotEditor's outline of the folder the
//! active document lives in.
//!
//! Upstream's pane is `FileBrowserViewController` over a `FileNode` tree: an
//! outline of the directory document's folder with a filter field, an *add*
//! menu, a context menu with the file operations, and keyboard navigation.
//! SubText keeps all of that; the folder is taken from the active document
//! (SubText has no directory documents), and the pane follows the document
//! when it changes, the way upstream re-selects the current document on
//! activation.
//!
//! # Where the work happens
//!
//! Reading a directory is I/O, so it never happens on the UI thread: loading
//! the tree, walking it for a filter, and the file operations all run on the
//! background executor and report back through the pane's entity, the same
//! seam [`crate::folder_find::FolderFindPane`] uses for its walk. A load that
//! is superseded by a newer one is dropped on arrival, so a slow folder can
//! never overwrite a newer view.
//!
//! # Fidelity notes
//!
//! * Sorting is upstream's `FileNode.sortOrder`: folders first (upstream's
//!   `BoolComparator` puts `true` first — its own `ComparatorTests` pin that),
//!   then names by `localizedStandardCompare`: case-insensitive, with digit
//!   runs compared as numbers, Finder-style.
//! * `.DS_Store` and `.git` are the only names upstream refuses; the same two
//!   are refused here.
//! * Filtering follows upstream's `updateFilter`: a half-second debounce, a
//!   case-insensitive name match, matched parents stay expanded, everything
//!   below a matched node shows whole, and an empty result shows *No Filter
//!   Results*. Adding a file or folder clears the filter first, as upstream's
//!   `addFile`/`addFolder` do — and because every action here works on paths
//!   rather than on tree nodes, adding while filtering cannot hold a stale
//!   node, which is the crash upstream fixed in 7.2.1.
//! * Duplicate names follow `FileCopyFormat`: *base copy*, then *base copy N*
//!   for the first free N, keeping the extension; new files and folders start
//!   from *Untitled* and *untitled folder*, numbered the same way.
//! * Moving to the Trash confirms with upstream's wording before touching the
//!   disk, and only the top-most selected items are trashed (a selection that
//!   contains a folder and its contents trashes the folder once).
//! * Expanded items persist in the settings as paths relative to the folder —
//!   the same shape upstream's `FileBrowserOutlineView` autosave stores.
//!
//! # What is deliberately different from upstream
//!
//! * Upstream renames by editing the filename in place and watches the folder
//!   with FSEvents. GPUI has no inline-editing table cell and no file-system
//!   watcher here, so there is no rename gesture, and external changes show up
//!   when the folder is next loaded (a document switch, or any file operation
//!   the pane performs itself).
//! * Upstream's *Space* opens Quick Look; there is no cross-platform Quick
//!   Look and no menu item carries it, so the key does nothing here.
//! * Upstream's search-field recents (`FileBrowserSearch`) live in
//!   `NSSearchField`'s own menu; the Input component has no recents
//!   affordance, so none is built.
//! * Upstream opens a file as soon as selecting it makes it the outline's
//!   only selection. Here a click selects, and a double click or Return
//!   opens — under one-window tabbed editing, opening on every click would
//!   churn tabs.
//! * Drag and drop is not reproduced; GPUI has no cross-application drag
//!   channel (the same call `folder_find.rs` makes).
//! * While a filter is up, clicking a directory selects it without folding:
//!   the visible expansion is derived from the matches, the way upstream
//!   expands the matched parents, and the persisted expansion set stays
//!   untouched until the filter ends.
//! * Selection moves with the arrow keys but the list does not scroll the
//!   moved-in row into view; the rows are plain elements in the sidebar's
//!   scroll view, and gpui-kit exposes scroll-to-item only for its own
//!   virtualized lists.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::base::input::InputEvent;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle},
    h_flex,
    input::{Input, InputState},
    menu::{ContextMenuExt as _, PopupMenuItem},
    popover::Popover,
    separator::Separator,
    spinner::Spinner,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, ElementId, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, WeakEntity,
    Window, div, rems,
};

use crate::localization;
use crate::settings::Settings;
use crate::workspace::Workspace;

/// How long typing in the filter field waits before the walk starts —
/// upstream's `Task.sleep(for: .seconds(0.5))`.
const FILTER_DEBOUNCE: Duration = Duration::from_millis(500);

/// How many nodes one background read may produce before it stops descending.
///
/// Upstream reads lazily per expansion and cannot run away; the filter walk
/// here reads whole branches, so the bound is what keeps a pathological folder
/// from pinning a worker thread forever. When the bound is hit the pane says
/// so in the status bar instead of silently hiding half the folder.
const MAX_NODES: usize = 50_000;

/// The indentation of one nesting level, in rem — the same step the Outline
/// inspector uses, so the two lists share one spine.
const INDENT_STEP: f32 = 0.75;

// ---------------------------------------------------------------------------
// The tree model
// ---------------------------------------------------------------------------

/// One entry in the browsed folder — upstream's `FileNode`, carrying only
/// what the pane renders and validates with.
#[derive(Debug, Clone)]
pub(crate) struct DirNode {
    /// The absolute path on disk. This is the node's identity: every action
    /// the pane performs works on paths, so a rebuild mid-gesture can never
    /// leave an action holding a node that no longer exists.
    path: PathBuf,
    name: String,
    is_directory: bool,
    is_hidden: bool,
    is_writable: bool,
    /// `None` while the directory has not been read yet; `Some(vec![])` once
    /// it has been read and found empty.
    children: Option<Vec<DirNode>>,
}

impl DirNode {
    fn leaf(path: PathBuf, is_directory: bool) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let metadata = std::fs::metadata(&path);
        let is_writable = metadata
            .map(|metadata| !metadata.permissions().readonly())
            .unwrap_or(true);
        Self {
            path,
            is_hidden: is_hidden_name(&name),
            name,
            is_directory,
            is_writable,
            children: (!is_directory).then(Vec::new),
        }
    }

    /// The path relative to the browser root, `/`-separated — the string the
    /// expanded-items setting stores, like upstream's
    /// `persistentObjectForItem`.
    fn relative_to(root: &Path, path: &Path) -> String {
        path.strip_prefix(root)
            .map(relative_to_string)
            .unwrap_or_default()
    }
}

fn relative_to_string(relative: &Path) -> String {
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// The two names upstream's `FileNode.accepts(filename:)` refuses.
fn accepts(name: &str) -> bool {
    !matches!(name, ".DS_Store" | ".git")
}

/// Whether `name` is a hidden entry: a leading dot, the way a Unix directory
/// shows it. Upstream reads `isHidden` from file metadata, which on every
/// platform this runs on agrees with the leading dot for the names this pane
/// can see.
fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.')
}

/// Read one directory's immediate children, sorted for display, with the two
/// refused names left out. Hidden entries are always read — hiding them is a
/// display decision, not a read decision, so the *Show Hidden Files* toggle
/// needs no re-read.
///
/// `budget` is how many nodes may still be produced; a walk that empties it
/// stops descending, and the caller sees the bound through the leftover.
fn read_children(dir: &Path, budget: &mut usize) -> std::io::Result<Vec<DirNode>> {
    let mut children = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if !accepts(&name) {
            continue;
        }
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        // `file_type` does not follow symlinks; a link to a folder browses
        // like a folder, which is what upstream's `isFolder` does for an alias.
        let is_directory = std::fs::metadata(entry.path())
            .map(|metadata| metadata.is_dir())
            .unwrap_or_else(|_| file_type.is_dir());
        let mut node = DirNode::leaf(entry.path(), is_directory);
        node.is_hidden = is_hidden_name(&name);
        children.push(node);
    }
    sort_children(&mut children);
    Ok(children)
}

/// Read a whole forest: the root's children, each with its own children read
/// recursively, bounded by `budget`. The filter walk needs the whole tree;
/// ordinary loads use [`read_children`] and stay lazy.
fn read_forest(root: &Path, budget: &mut usize) -> std::io::Result<Vec<DirNode>> {
    let mut nodes = read_children(root, budget)?;
    fill_children(&mut nodes, budget);
    Ok(nodes)
}

fn fill_children(nodes: &mut [DirNode], budget: &mut usize) {
    for node in nodes {
        if *budget == 0 {
            return;
        }
        if node.is_directory && node.children.is_none() {
            match read_children(&node.path, budget) {
                Ok(children) => {
                    let mut children = children;
                    fill_children(&mut children, budget);
                    node.children = Some(children);
                }
                // A directory that cannot be read (permissions) shows empty
                // rather than taking the whole tree down — upstream logs and
                // keeps the cached children nil for the same reason.
                Err(_) => node.children = Some(Vec::new()),
            }
        }
    }
}

/// Sort a slice of children the way upstream's `FileNode.sortOrder` does:
/// folders first (`BoolComparator` puts `true` first), then names by
/// `localizedStandardCompare`.
fn sort_children(children: &mut [DirNode]) {
    children.sort_by(compare_nodes);
}

fn compare_nodes(a: &DirNode, b: &DirNode) -> Ordering {
    b.is_directory
        .cmp(&a.is_directory)
        .then_with(|| compare_names(&a.name, &b.name))
}

/// `localizedStandardCompare`: compare names case-insensitively, and compare
/// runs of digits as numbers, so `file10` sorts after `file2` the way Finder
/// shows them.
fn compare_names(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        // Compare leading digit runs numerically first.
        let a_digits = a.chars().take_while(char::is_ascii_digit).count();
        let b_digits = b.chars().take_while(char::is_ascii_digit).count();
        if a_digits > 0 && b_digits > 0 {
            let (a_run, a_rest) = a.split_at(a_digits);
            let (b_run, b_rest) = b.split_at(b_digits);
            let order = compare_digit_runs(a_run, b_run);
            if order != Ordering::Equal {
                return order;
            }
            a = a_rest;
            b = b_rest;
            continue;
        }
        // A digit run sorts before a letter at the same position.
        if a_digits > 0 {
            return if b.is_empty() {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        if b_digits > 0 {
            return if a.is_empty() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }

        let Some(a_char) = a.chars().next() else {
            return if b.is_empty() {
                Ordering::Equal
            } else {
                Ordering::Less
            };
        };
        let Some(b_char) = b.chars().next() else {
            return Ordering::Greater;
        };
        let order = a_char
            .to_lowercase()
            .cmp(b_char.to_lowercase())
            // The case-insensitive pass cannot separate "A" from "a"; the
            // byte order keeps the sort deterministic.
            .then_with(|| a_char.cmp(&b_char));
        if order != Ordering::Equal {
            return order;
        }
        a = &a[a_char.len_utf8()..];
        b = &b[b_char.len_utf8()..];
    }
}

/// Compare two digit runs as numbers: the longer one wins, then digit by
/// digit. Runs carry no sign and the comparison never builds a number, so
/// this stays exact for any length.
fn compare_digit_runs(a: &str, b: &str) -> Ordering {
    let a = a.trim_start_matches('0');
    let b = b.trim_start_matches('0');
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

// ---------------------------------------------------------------------------
// Filtering
// ---------------------------------------------------------------------------

/// What one filter pass concluded about the tree — upstream's per-node
/// `FilterState`, collected into sets keyed by path.
#[derive(Debug, Default, Clone)]
pub(crate) struct FilterMatches {
    /// The query the walk ran with.
    query: String,
    /// Nodes whose own name matched the query.
    direct: HashSet<PathBuf>,
    /// Nodes with a matched descendant — the directories that stay expanded.
    descendants: HashSet<PathBuf>,
    /// Whether the walk stopped at [`MAX_NODES`].
    truncated: bool,
}

impl FilterMatches {
    fn direct(&self, path: &Path) -> bool {
        self.direct.contains(path)
    }
}

/// Find `query` inside `name` case-insensitively, returning the byte range of
/// the match in `name`. The scan walks character boundaries, so the range it
/// returns is always sliceable.
fn contains_ignore_case(name: &str, query: &str) -> Option<Range<usize>> {
    if query.is_empty() {
        return None;
    }
    let query_chars: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let name_chars: Vec<(usize, char)> = name
        .char_indices()
        .flat_map(|(index, ch)| ch.to_lowercase().map(move |lower| (index, lower)))
        .collect();
    if name_chars.len() < query_chars.len() {
        return None;
    }
    for start in 0..=(name_chars.len() - query_chars.len()) {
        if name_chars[start..start + query_chars.len()]
            .iter()
            .map(|(_, ch)| *ch)
            .eq(query_chars.iter().copied())
        {
            let from = name_chars[start].0;
            let end_index = start + query_chars.len();
            let to = name_chars
                .get(end_index)
                .map(|(index, _)| *index)
                .unwrap_or(name.len());
            return Some(from..to);
        }
    }
    None
}

/// Walk a loaded forest recording who matched the query and who has a matched
/// descendant — the recursive half of upstream's `FileNode.filter(with:)`,
/// without the file reading: the caller reads the directories it has not read
/// yet before handing the forest here.
pub(crate) fn compute_matches(nodes: &[DirNode], query: &str, matches: &mut FilterMatches) {
    for node in nodes {
        let mut has_matched_descendant = false;
        if let Some(children) = &node.children {
            compute_matches(children, query, matches);
            has_matched_descendant = children.iter().any(|child| {
                matches.direct(&child.path) || matches.descendants.contains(&child.path)
            });
        }
        if contains_ignore_case(&node.name, query).is_some() {
            matches.direct.insert(node.path.clone());
        }
        if has_matched_descendant {
            matches.descendants.insert(node.path.clone());
        }
    }
}

/// One visible row of the browser.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub path: PathBuf,
    pub name: String,
    /// The path relative to the root, `/`-separated — the row's identity.
    pub relative: String,
    pub is_directory: bool,
    pub is_hidden: bool,
    pub is_writable: bool,
    pub depth: usize,
    pub is_expanded: bool,
    pub is_selected: bool,
    /// The query's range in `name`, when the row itself matched the filter.
    pub match_range: Option<Range<usize>>,
}

/// Flatten a forest into the rows the pane draws: depth-first, honoring
/// expansion, hidden-file visibility and the filter.
///
/// Expansion during filtering is derived, not read from `expanded`: upstream
/// expands every parent of a matched node after filtering and restores the
/// pre-filter expansion when the filter ends — keeping the persisted set
/// untouched while the filter is up reproduces both. `matched_ancestor` says
/// whether a strict ancestor's own name matched; everything below a matched
/// node shows whole, as upstream's `filteredChildren` does, while the other
/// branches show only their matched paths.
/// The view state `flatten_rows` reads while it walks: what the pane holds
/// plus where the walk currently is. One struct keeps the walk's signature at
/// its data instead of at nine loose parameters.
pub(crate) struct RowView<'a> {
    root: &'a Path,
    shows_hidden: bool,
    expanded: &'a HashSet<String>,
    selected: &'a BTreeSet<PathBuf>,
    filter: Option<&'a FilterMatches>,
}

pub(crate) fn flatten_rows(
    nodes: &[DirNode],
    view: &RowView<'_>,
    depth: usize,
    matched_ancestor: bool,
    rows: &mut Vec<Row>,
) {
    for node in nodes {
        if node.is_hidden && !view.shows_hidden {
            continue;
        }
        let direct = view
            .filter
            .is_some_and(|matches| matches.direct(&node.path));
        if let Some(matches) = view.filter {
            let visible = matched_ancestor || direct || matches.descendants.contains(&node.path);
            if !visible {
                continue;
            }
        }
        let relative = DirNode::relative_to(view.root, &node.path);
        let expanded_now = match view.filter {
            None => view.expanded.contains(&relative),
            Some(matches) => {
                view.expanded.contains(&relative)
                    || matches.descendants.contains(&node.path)
                    || direct
            }
        };
        let mut row = Row {
            path: node.path.clone(),
            name: node.name.clone(),
            relative,
            is_directory: node.is_directory,
            is_hidden: node.is_hidden,
            is_writable: node.is_writable,
            depth,
            is_expanded: expanded_now,
            is_selected: view.selected.contains(&node.path),
            match_range: None,
        };
        if direct && let Some(matches) = view.filter {
            row.match_range = contains_ignore_case(&node.name, &matches.query);
        }
        rows.push(row);
        if !expanded_now {
            continue;
        }
        let Some(children) = &node.children else {
            continue;
        };
        flatten_rows(children, view, depth + 1, matched_ancestor || direct, rows);
    }
}

// ---------------------------------------------------------------------------
// Naming
// ---------------------------------------------------------------------------

/// The next free name for a duplicate of `name`, following upstream's
/// `FileCopyFormat` and `appendingUniqueNumber`: *base copy*, then *base copy
/// N* from the number the name already carries, keeping the extension.
///
/// `taken` answers whether a candidate name is already used.
pub(crate) fn duplicate_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, extension) = split_extension(name);
    let (base, mut count) = parse_copy(stem);
    loop {
        let candidate = join_extension(&copy_name(&base, count), extension);
        if !taken(&candidate) {
            return candidate;
        }
        count += 1;
    }
}

/// *base copy* for the first copy, *base copy N* from the second on —
/// `FileCopyFormat.single` and `.numbered`.
fn copy_name(base: &str, count: u64) -> String {
    if count <= 1 {
        format!("{base} copy")
    } else {
        format!("{base} copy {count}")
    }
}

/// Parse *base copy* / *base copy N* back into `(base, N)`, the inverse of
/// [`copy_name`]. Anything else is its own base at count 1.
fn parse_copy(stem: &str) -> (String, u64) {
    if let Some(rest) = stem.strip_suffix(" copy") {
        return (rest.to_string(), 1);
    }
    if let Some((head, tail)) = stem.rsplit_once(" copy ")
        && !tail.is_empty()
        && tail.chars().all(|ch: char| ch.is_ascii_digit())
        && let Ok(count) = tail.parse::<u64>()
        && count >= 2
        && copy_name(head, count) == stem
    {
        return (head.to_string(), count);
    }
    (stem.to_string(), 1)
}

/// Split `name` into stem and extension at the last dot, the way
/// `deletingPathExtension`/`pathExtension` do. A leading dot belongs to a
/// hidden file's stem, not to an extension.
fn split_extension(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(index) if index > 0 => (&name[..index], Some(&name[index..])),
        _ => (name, None),
    }
}

fn join_extension(stem: &str, extension: Option<&str>) -> String {
    match extension {
        Some(extension) => format!("{stem}{extension}"),
        None => stem.to_string(),
    }
}

/// The next free name for a new item: `base`, then `base N` from two on —
/// upstream's default `NumberingFormat`.
pub(crate) fn numbered_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    for count in 2u64.. {
        let candidate = format!("{base} {count}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!("a free name is found within u64 steps")
}

/// Of a set of selected paths, keep only the top-most: a path that sits inside
/// another selected path is covered by it. This is upstream's
/// `topLevelNodes(in:)`, which is what makes trashing a folder and one of its
/// files trash the folder once.
pub(crate) fn top_level_paths(paths: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|path| {
            !paths
                .iter()
                .any(|other| other.as_path() != path.as_path() && path.starts_with(other))
        })
        .cloned()
        .collect()
}

/// Copy a directory and everything under it. `std::fs::copy` handles files;
/// directories recurse.
fn copy_dir_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Trashing
// ---------------------------------------------------------------------------

/// Where moving an item to the Trash ended up.
enum TrashOutcome {
    Moved,
    /// Linux without `gio`: nothing was touched, and the second confirmation
    /// has to be asked for before a permanent delete may run. Only the Linux
    /// trashing path constructs it.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    NoTrashService,
    Failed(String),
}

/// Move one path to the platform's Trash — the per-item call upstream's
/// `trashItem` makes. Runs on the background executor; nothing here may touch
/// the UI thread.
///
/// * macOS: a rename into `~/.Trash`, with the basename uniquified on a
///   clash. `FileManager.trashItem` does the same move plus Put-Back
///   metadata; a rename is dependency-free and silent, at the cost of the
///   restore information.
/// * Linux: `gio trash`, the freedesktop Trash service. Without it the caller
///   falls back to a permanent delete behind a second confirmation.
/// * Windows: PowerShell's `Microsoft.VisualBasic.FileIO`, which sends files
///   and directories to the Recycle Bin.
fn trash_path(path: &Path) -> TrashOutcome {
    #[cfg(target_os = "macos")]
    {
        trash_on_macos(path)
    }
    #[cfg(target_os = "linux")]
    {
        trash_on_linux(path)
    }
    #[cfg(target_os = "windows")]
    {
        trash_on_windows(path)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = path;
        TrashOutcome::Failed("trashing is not supported on this platform".to_string())
    }
}

#[cfg(target_os = "macos")]
fn trash_on_macos(path: &Path) -> TrashOutcome {
    let Some(file_name) = path.file_name() else {
        return TrashOutcome::Failed(format!("{} has no file name", path.display()));
    };
    let Some(home) = std::env::var_os("HOME") else {
        return TrashOutcome::Failed("the home folder is unknown".to_string());
    };
    let trash_dir = PathBuf::from(home).join(".Trash");
    if !trash_dir.is_dir() {
        return TrashOutcome::Failed("the Trash folder cannot be found".to_string());
    }
    let mut candidate = trash_dir.join(file_name);
    if candidate.exists() {
        // Same numbering rule as a new item: the first free *name N*.
        let owned = file_name.to_string_lossy().into_owned();
        let (stem, extension) = split_extension(&owned);
        let numbered = numbered_name(stem, |name| {
            trash_dir.join(join_extension(name, extension)).exists()
        });
        candidate = trash_dir.join(join_extension(&numbered, extension));
    }
    match std::fs::rename(path, &candidate) {
        Ok(()) => TrashOutcome::Moved,
        Err(error) => TrashOutcome::Failed(error.to_string()),
    }
}

#[cfg(target_os = "linux")]
fn trash_on_linux(path: &Path) -> TrashOutcome {
    match std::process::Command::new("gio")
        .arg("trash")
        .arg(path)
        .output()
    {
        Ok(output) if output.status.success() => TrashOutcome::Moved,
        Ok(output) => {
            TrashOutcome::Failed(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
        // `gio` itself is missing: there is no Trash service to call.
        Err(_) => TrashOutcome::NoTrashService,
    }
}

#[cfg(target_os = "windows")]
fn trash_on_windows(path: &Path) -> TrashOutcome {
    let quoted = path.display().to_string().replace('\'', "''");
    let method = if path.is_dir() {
        "DeleteDirectory"
    } else {
        "DeleteFile"
    };
    let script = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; \
         [Microsoft.VisualBasic.FileIO.FileSystem]::{method}('{quoted}', \
         'OnlyErrorDialogs', 'SendToRecycleBin')"
    );
    match std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
    {
        Ok(output) if output.status.success() => TrashOutcome::Moved,
        Ok(output) => {
            TrashOutcome::Failed(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
        Err(error) => TrashOutcome::Failed(error.to_string()),
    }
}

// ---------------------------------------------------------------------------
// The pane
// ---------------------------------------------------------------------------

/// What the pane is doing with the filter — one variant per visible state.
#[derive(Clone)]
enum FilterState {
    /// No query; the whole tree shows.
    Idle,
    /// Typing whose debounce has not run out yet; the spinner runs from here.
    Typing(String),
    /// A walk's answer is on screen.
    Applied(String, FilterMatches),
}

/// The *File Browser* pane.
pub struct FileBrowserPane {
    workspace: WeakEntity<Workspace>,
    /// The window this pane lives in, for the dialogs and the filter field
    /// the pane clears while its own context has no window.
    window_handle: gpui_kit::AnyWindowHandle,

    filter: Entity<InputState>,

    /// The folder being browsed — the active document's folder.
    root: Option<PathBuf>,
    /// The loaded forest below `root`.
    nodes: Vec<DirNode>,
    /// Whether a root load is in flight. Guards the render-time follow, so a
    /// slow folder cannot start a second walk while the first is running.
    loading: bool,
    /// The last filter walk hit [`MAX_NODES`] and stopped early.
    truncated: bool,

    /// Relative paths of expanded directories, persisted — upstream's
    /// `FileBrowserOutlineView` autosave.
    expanded: HashSet<String>,
    shows_hidden_files: bool,

    /// The selected rows, by path.
    selected: BTreeSet<PathBuf>,
    /// Where shift-extended selections grow from.
    anchor: Option<PathBuf>,

    filter_state: FilterState,
    /// Bumped per filter run so a slow walk's answer cannot overwrite a newer
    /// one's.
    generation: u64,
    /// The file to select as soon as the branch it lives in has loaded — the
    /// arrival point of *New File*, *Duplicate* and *Reveal in File Browser*.
    pending_selection: Option<PathBuf>,
    /// Whether the load that lands next should select the active document —
    /// upstream's `selectCurrentDocument()`.
    select_document_on_load: bool,

    /// Which popovers are open. Popovers are controlled, so their open state
    /// has to live somewhere that outlives a render.
    menus: HashMap<&'static str, bool>,

    results_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl FileBrowserPane {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(localization::t("Filter")));
        // Typing arms the debounce; clearing it ends the filter at once.
        let filter_changes = cx.subscribe(
            &filter,
            |this: &mut Self, _input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.filter_changed(cx);
                }
            },
        );

        let mut expanded = HashSet::new();
        expanded.extend(settings.file_browser_expanded_items.iter().cloned());

        Self {
            workspace,
            window_handle: window.window_handle(),
            filter,
            root: None,
            nodes: Vec::new(),
            loading: false,
            truncated: false,
            expanded,
            shows_hidden_files: settings.file_browser_shows_hidden_files,
            selected: BTreeSet::new(),
            anchor: None,
            filter_state: FilterState::Idle,
            generation: 0,
            pending_selection: None,
            select_document_on_load: true,
            menus: HashMap::new(),
            results_focus: cx.focus_handle(),
            _subscriptions: vec![filter_changes],
        }
    }

    // ---- state -----------------------------------------------------------

    fn is_menu_open(&self, id: &str) -> bool {
        self.menus.get(id).copied().unwrap_or(false)
    }

    fn set_menu_open(&mut self, id: &'static str, open: bool) {
        self.menus.insert(id, open);
    }

    /// Whether a filter query is typed or on screen.
    fn is_filtering(&self) -> bool {
        !matches!(self.filter_state, FilterState::Idle)
    }

    /// The matches of the applied filter, when one is on screen.
    fn applied_matches(&self) -> Option<&FilterMatches> {
        match &self.filter_state {
            FilterState::Applied(_, matches) => Some(matches),
            _ => None,
        }
    }

    /// The active filter query, when one is typed or shown.
    fn active_query(&self) -> Option<&str> {
        match &self.filter_state {
            FilterState::Typing(query) | FilterState::Applied(query, _) => Some(query),
            FilterState::Idle => None,
        }
    }

    /// Write the expansion set and the hidden switch back to the settings
    /// file. CotEditor keeps both in `UserDefaults`; the settings file is
    /// SubText's equivalent store.
    fn persist(&self, cx: &mut Context<Self>) {
        let mut items: Vec<String> = self.expanded.iter().cloned().collect();
        items.sort();
        let shows_hidden = self.shows_hidden_files;
        self.workspace
            .update(cx, move |workspace, _cx| {
                let settings = &mut workspace.settings;
                settings.file_browser_expanded_items = items;
                settings.file_browser_shows_hidden_files = shows_hidden;
                let _ = settings.save();
            })
            .ok();
    }

    fn say(&self, message: String, cx: &mut Context<Self>) {
        self.workspace
            .update(cx, |workspace, cx| workspace.notice(message, cx))
            .ok();
    }

    // ---- following the active document -----------------------------------

    /// Point the browser at the active document's folder, if it moved.
    ///
    /// Called from `render`, which is what "the pane is visible" means here —
    /// upstream reloads in `viewWillAppear` for the same reason. A folder that
    /// has not changed costs one `Option` comparison; a new folder starts one
    /// background load, and `loading` keeps a slow one from restarting itself
    /// every frame.
    fn follow_document(&mut self, cx: &mut Context<Self>) {
        let directory = self
            .workspace
            .upgrade()
            .and_then(|workspace| workspace.read(cx).active_directory());
        if directory == self.root || self.loading {
            return;
        }
        self.load_root(directory, cx);
    }

    fn load_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root.clone();
        self.nodes = Vec::new();
        self.truncated = false;
        self.selected.clear();
        self.anchor = None;
        self.loading = true;
        // A new folder is a fresh stage: upstream's `selectCurrentDocument`
        // runs on activation, so the document the pane was opened for is the
        // first thing highlighted.
        self.select_document_on_load = true;
        self.pending_selection = None;
        cx.notify();

        let Some(root) = root else {
            self.loading = false;
            cx.notify();
            return;
        };
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let outcome = executor
                .spawn(async move {
                    let mut budget = MAX_NODES;
                    read_children(&root, &mut budget)
                })
                .await;
            this.update(cx, |pane, cx| {
                pane.loading = false;
                match outcome {
                    Ok(nodes) => pane.nodes = nodes,
                    Err(_) => pane.say(
                        localization::t("The folder cannot be found.").to_string(),
                        cx,
                    ),
                }
                pane.settle_after_load(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Read the children of every directory on the chain from the root down to
    /// `path`'s parent, in the background, and then run whatever selection was
    /// waiting for them — the arrival path of *Reveal in File Browser*.
    fn ensure_chain(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if !path.starts_with(&root) {
            return;
        }
        self.pending_selection = Some(path.clone());
        cx.spawn(async move |this, cx| {
            // The chain is a handful of directories; read them all on the
            // worker and slot the whole set in together.
            let mut loaded: Vec<(PathBuf, std::io::Result<Vec<DirNode>>)> = Vec::new();
            let mut dir = path.parent().map(Path::to_path_buf);
            while let Some(current) = dir {
                if !current.starts_with(&root) {
                    break;
                }
                let mut budget = usize::MAX;
                loaded.push((current.clone(), read_children(&current, &mut budget)));
                dir = current.parent().map(Path::to_path_buf);
                if current == root {
                    break;
                }
            }
            this.update(cx, |pane, cx| {
                for (dir, children) in loaded {
                    pane.insert_children(&dir, children);
                }
                pane.settle_after_load(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Read one directory's children in the background and slot them in when
    /// they arrive — upstream's lazy `FileNode.children`.
    fn ensure_children(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut budget = usize::MAX;
            let children = read_children(&dir, &mut budget);
            this.update(cx, |pane, cx| {
                pane.insert_children(&dir, children);
                pane.settle_after_load(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Store one directory's freshly read children, if the branch is still
    /// where it was when the read started. The root itself is not a node in
    /// the forest — its children *are* the forest — so a root read replaces
    /// it wholesale.
    fn insert_children(&mut self, dir: &Path, children: std::io::Result<Vec<DirNode>>) {
        let Ok(children) = children else {
            return;
        };
        if self.root.as_deref() == Some(dir) {
            self.nodes = children;
            return;
        }
        if let Some(node) = Self::node_at_mut(&mut self.nodes, dir) {
            node.children = Some(children);
        }
    }

    fn node_at<'a>(nodes: &'a [DirNode], path: &Path) -> Option<&'a DirNode> {
        for node in nodes {
            if node.path == path {
                return Some(node);
            }
            if node.is_directory
                && path.starts_with(&node.path)
                && let Some(children) = node.children.as_ref()
                && let Some(found) = Self::node_at(children, path)
            {
                return Some(found);
            }
        }
        None
    }

    fn node_at_mut<'a>(nodes: &'a mut [DirNode], path: &Path) -> Option<&'a mut DirNode> {
        for node in nodes {
            if node.path == path {
                return Some(node);
            }
            if node.is_directory
                && path.starts_with(&node.path)
                && let Some(children) = node.children.as_mut()
                && let Some(found) = Self::node_at_mut(children, path)
            {
                return Some(found);
            }
        }
        None
    }

    /// The relative paths of `path`'s ancestors below the root, nearest last —
    /// the set to expand so `path` is on screen.
    fn ancestor_relatives(&self, path: &Path) -> Vec<String> {
        let Some(root) = &self.root else {
            return Vec::new();
        };
        let mut relatives = Vec::new();
        let mut dir = path.parent().map(Path::to_path_buf);
        while let Some(current) = dir {
            if !current.starts_with(root) {
                break;
            }
            let relative = DirNode::relative_to(root, &current);
            if relative.is_empty() {
                break;
            }
            relatives.push(relative);
            dir = current.parent().map(Path::to_path_buf);
        }
        relatives
    }

    /// Consume whatever a finished load promised: the active document's row,
    /// or an explicit pending selection.
    fn settle_after_load(&mut self, cx: &mut Context<Self>) {
        let document = self
            .workspace
            .upgrade()
            .and_then(|workspace| workspace.read(cx).active_document_path());
        let target = self
            .pending_selection
            .take()
            .or_else(|| self.select_document_on_load.then_some(document).flatten());
        self.select_document_on_load = false;
        let Some(target) = target else { return };
        if self
            .root
            .as_deref()
            .is_none_or(|root| !target.starts_with(root))
        {
            return;
        }
        // Expand the ancestors so the row is on screen — upstream's
        // `select(node:)` expands `node.parents.reversed()` first.
        let mut changed = false;
        for relative in self.ancestor_relatives(&target) {
            changed |= self.expanded.insert(relative);
        }
        if changed {
            self.persist(cx);
        }
        self.selected.clear();
        self.selected.insert(target.clone());
        self.anchor = Some(target);
    }

    // ---- filter ----------------------------------------------------------

    /// Typing in the filter field. The query is stored and the half-second
    /// debounce starts; a cleared field ends the filter at once, the way
    /// upstream's `filterTextDidChange` branches on `isFiltering`.
    fn filter_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.filter.read(cx).value().to_string();
        if query.is_empty() {
            self.generation += 1;
            self.filter_state = FilterState::Idle;
            cx.notify();
            return;
        }
        self.filter_state = FilterState::Typing(query);
        self.schedule_filter_walk(cx);
    }

    fn schedule_filter_walk(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        cx.notify();

        cx.spawn(async move |this, cx| {
            // Upstream sleeps half a second before filtering, so fast typing
            // never starts a walk per keystroke.
            cx.background_executor().timer(FILTER_DEBOUNCE).await;

            let (query, root) = this
                .update(cx, |pane, _| match &pane.filter_state {
                    FilterState::Typing(query) => (query.clone(), pane.root.clone()),
                    _ => (String::new(), None),
                })
                .unwrap_or_default();
            if query.is_empty() {
                return;
            }
            let Some(root) = root else { return };

            let executor = cx.background_executor().clone();
            // The walk reads every directory below the root — the same
            // reading upstream's `filter(with:)` does for its uncached
            // children.
            let walk_query = query.clone();
            let outcome = executor
                .spawn(async move {
                    let mut budget = MAX_NODES;
                    match read_forest(&root, &mut budget) {
                        Err(error) => Err(error.to_string()),
                        Ok(children) => {
                            let truncated = budget == 0;
                            let mut matches = FilterMatches {
                                query: walk_query.clone(),
                                truncated,
                                ..FilterMatches::default()
                            };
                            compute_matches(&children, &walk_query, &mut matches);
                            Ok((children, matches))
                        }
                    }
                })
                .await;

            this.update(cx, |pane, cx| {
                if pane.generation != generation {
                    return;
                }
                match outcome {
                    Ok((children, matches)) => {
                        pane.truncated = matches.truncated;
                        pane.nodes = children;
                        pane.filter_state = FilterState::Applied(query.clone(), matches);
                        if pane.truncated {
                            pane.say(localization::t("Search Limit Reached").to_string(), cx);
                        }
                    }
                    Err(error) => {
                        pane.filter_state = FilterState::Idle;
                        pane.say(error, cx);
                    }
                }
                pane.settle_after_load(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Re-run the walk for the query already on screen — the refresh a
    /// duplicate needs while a filter is up, so the copy shows when its name
    /// matches.
    fn rerun_filter(&mut self, cx: &mut Context<Self>) {
        if let FilterState::Applied(query, _) = self.filter_state.clone() {
            self.filter_state = FilterState::Typing(query);
            self.schedule_filter_walk(cx);
        }
    }

    /// Drop the filter and restore the pre-filter expansion — upstream's
    /// `endFilter`, minus the snapshot bookkeeping this pane never took.
    ///
    /// Because expansion during filtering was derived rather than stored,
    /// nothing needs restoring: the persisted set never moved. The field is
    /// cleared through the window handle from a spawned task, since call
    /// sites hold no window and clearing inside the current update cycle
    /// would re-enter it.
    fn clear_filter(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.filter_state = FilterState::Idle;
        let window_handle = self.window_handle;
        let filter = self.filter.clone();
        cx.spawn(async move |_, cx| {
            let _ = window_handle.update(cx, |_, window, cx| {
                filter.update(cx, |state, cx| state.set_value("", window, cx));
            });
        })
        .detach();
        cx.notify();
    }

    // ---- rows ------------------------------------------------------------

    /// The rows the pane draws right now.
    fn visible_rows(&self, root: &Path) -> Vec<Row> {
        let mut rows = Vec::new();
        let view = RowView {
            root,
            shows_hidden: self.shows_hidden_files,
            expanded: &self.expanded,
            selected: &self.selected,
            filter: self.applied_matches(),
        };
        flatten_rows(&self.nodes, &view, 0, false, &mut rows);
        rows
    }

    fn toggle_row(&mut self, row: &Row, cx: &mut Context<Self>) {
        if !row.is_directory || self.is_filtering() {
            return;
        }
        if self.expanded.remove(&row.relative) {
            self.persist(cx);
        } else {
            self.expanded.insert(row.relative.clone());
            self.persist(cx);
            self.ensure_children(row.path.clone(), cx);
        }
        cx.notify();
    }

    fn select_row(&mut self, row: &Row, extend: bool, toggle: bool, cx: &mut Context<Self>) {
        if toggle && !extend {
            if self.selected.contains(&row.path) {
                self.selected.remove(&row.path);
            } else {
                self.selected.insert(row.path.clone());
            }
            self.anchor = Some(row.path.clone());
            cx.notify();
            return;
        }
        if extend {
            // Shift grows the selection from the anchor through the clicked
            // row, in visible order.
            let anchor = self.anchor.clone().unwrap_or_else(|| row.path.clone());
            let Some(root) = &self.root else { return };
            let rows = self.visible_rows(root);
            let from = rows.iter().position(|row| row.path == anchor);
            let to = rows.iter().position(|listed| listed.path == row.path);
            if let (Some(from), Some(to)) = (from, to) {
                let (from, to) = (from.min(to), from.max(to));
                self.selected = rows[from..=to].iter().map(|row| row.path.clone()).collect();
            } else {
                self.selected.insert(row.path.clone());
            }
            cx.notify();
            return;
        }
        self.selected.clear();
        self.selected.insert(row.path.clone());
        self.anchor = Some(row.path.clone());
        cx.notify();
    }

    /// The folder a *New File* / *New Folder* lands in: the selected folder
    /// itself, the parent of the selected file, or the root — upstream's
    /// `targetFolderNode(for:)`, reduced to a single selection.
    fn target_folder(&self) -> Option<PathBuf> {
        let root = self.root.clone()?;
        let mut target = root;
        if self.selected.len() == 1
            && let Some(path) = self.selected.iter().next()
            && let Some(node) = Self::node_at(&self.nodes, path)
        {
            target = if node.is_directory {
                node.path.clone()
            } else {
                node.path.parent().map(Path::to_path_buf).unwrap_or(target)
            };
        }
        Some(target)
    }

    /// Whether the folder a *New File* / *New Folder* would land in accepts
    /// writes — upstream's `targetFolderNode(for:)?.file.isWritable`.
    fn target_is_writable(&self) -> bool {
        self.target_folder()
            .and_then(|folder| std::fs::metadata(folder).ok())
            .is_none_or(|metadata| !metadata.permissions().readonly())
    }

    /// The file the pane opens with the workspace: the single selected row
    /// that is not a folder.
    fn selected_file(&self) -> Option<PathBuf> {
        if self.selected.len() != 1 {
            return None;
        }
        let path = self.selected.iter().next()?.clone();
        let is_directory = match Self::node_at(&self.nodes, &path) {
            Some(node) => node.is_directory,
            // A row that fell out of the loaded tree is judged on disk.
            None => path.is_dir(),
        };
        (!is_directory).then_some(path)
    }

    // ---- actions ---------------------------------------------------------

    /// Open the selected file through the workspace, which owns the
    /// *Open documents in tabs* decision.
    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected_file() else {
            return;
        };
        self.workspace
            .update(cx, |workspace, cx| workspace.open_path(path, window, cx))
            .ok();
    }

    /// Open a row in its own window — files through the workspace, folders
    /// with a status-bar explanation, because SubText has no directory
    /// documents to browse a folder with.
    fn open_in_new_window(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path.is_dir() {
            self.say(
                localization::t("Opening a folder in its own window is not supported.").to_string(),
                cx,
            );
            return;
        }
        self.workspace
            .update(cx, |workspace, cx| {
                workspace.open_file_in_new_window(path, cx)
            })
            .ok();
    }

    /// ⌘C: the selected paths, newline separated, as plain text — upstream
    /// 7.2.1 `ca52497`, which moved off file-URL pasteboard objects.
    fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        let text = self
            .selected
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
    }

    /// Delete the selection: confirm first, with upstream's wording.
    fn confirm_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = top_level_paths(&self.selected);
        if paths.is_empty() {
            return;
        }
        let count = paths.len();
        let title = if count == 1 {
            let name = paths[0]
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            localization::tf("Do you want to move “{}” to the Trash?", &[&name])
        } else {
            localization::tf(
                "Do you want to move {} selected items to the Trash?",
                &[&count],
            )
        };
        let message = SharedString::from(localization::t("This operation cannot be undone."));
        let ok = SharedString::from(localization::t("Move to Trash"));
        let cancel = SharedString::from(localization::t("Cancel"));
        let pane = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let pane = pane.clone();
            let paths = paths.clone();
            alert
                .title(SharedString::from(title.clone()))
                .description(message.clone())
                .show_cancel(true)
                .ok_text(ok.clone())
                .cancel_text(cancel.clone())
                .on_ok(move |_, _, cx| {
                    let pane = pane.clone();
                    let paths = paths.clone();
                    pane.update(cx, |pane, cx| pane.trash(paths, cx)).ok();
                    true
                })
        });
    }

    /// Trash the given paths in the background, then refresh the branches
    /// they came from.
    fn trash(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let window_handle = self.window_handle;
        cx.spawn(async move |this, cx| {
            let mut failed: Vec<(String, String)> = Vec::new();
            let mut no_service = false;
            for path in &paths {
                match trash_path(path) {
                    TrashOutcome::Moved => {}
                    TrashOutcome::NoTrashService => no_service = true,
                    TrashOutcome::Failed(error) => failed.push((path.display().to_string(), error)),
                }
            }

            let had_failures = !failed.is_empty();
            this.update(cx, |pane, cx| {
                if let Some((path, error)) = failed.first() {
                    pane.say(
                        localization::tf("Could not move “{}” to the Trash: {}", &[path, error]),
                        cx,
                    );
                }
            })
            .ok();

            if no_service {
                // Linux without `gio`: the second confirmation comes before
                // anything is deleted, so nothing was touched above.
                let pane = this.clone();
                let _ = window_handle.update(cx, |_, window, cx| {
                    if let Some(pane) = pane.upgrade() {
                        pane.update(cx, |pane, cx| {
                            pane.confirm_permanent_delete(paths.clone(), window, cx)
                        });
                    }
                });
                return;
            }
            if !had_failures {
                this.update(cx, |pane, cx| pane.forget_paths(&paths, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// The second confirmation Linux asks for when there is no Trash service:
    /// a permanent delete, spelled out as such.
    fn confirm_permanent_delete(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = paths.len();
        let title = if count == 1 {
            let name = paths[0]
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            localization::tf("Permanently delete “{}”?", &[&name])
        } else {
            localization::tf("Permanently delete {} items?", &[&count])
        };
        let message = SharedString::from(localization::t(
            "No Trash service was found, so the items will be deleted immediately. This cannot be undone.",
        ));
        let ok = SharedString::from(localization::t("Delete"));
        let cancel = SharedString::from(localization::t("Cancel"));
        let pane = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let pane = pane.clone();
            let paths = paths.clone();
            alert
                .title(SharedString::from(title.clone()))
                .description(message.clone())
                .show_cancel(true)
                .ok_text(ok.clone())
                .cancel_text(cancel.clone())
                .on_ok(move |_, _, cx| {
                    let pane = pane.clone();
                    let paths = paths.clone();
                    pane.update(cx, |pane, cx| pane.delete_permanently(paths, cx))
                        .ok();
                    true
                })
        });
    }

    /// Delete for real — only after both confirmations, and only inside the
    /// browsed folder, which is the guard that keeps a stale or foreign path
    /// from reaching `remove_dir_all`.
    fn delete_permanently(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            let mut failed: Vec<(String, String)> = Vec::new();
            for path in &paths {
                let guarded = root.as_ref().is_some_and(|root| path.starts_with(root));
                let outcome = if !guarded {
                    Err("the item is outside the browsed folder".to_string())
                } else if path.is_dir() {
                    std::fs::remove_dir_all(path).map_err(|error| error.to_string())
                } else {
                    std::fs::remove_file(path).map_err(|error| error.to_string())
                };
                if let Err(error) = outcome {
                    failed.push((path.display().to_string(), error.to_string()));
                }
            }
            let had_failures = !failed.is_empty();
            this.update(cx, |pane, cx| {
                if let Some((path, error)) = failed.first() {
                    pane.say(
                        localization::tf("Could not delete “{}”: {}", &[path, error]),
                        cx,
                    );
                }
            })
            .ok();
            if !had_failures {
                this.update(cx, |pane, cx| pane.forget_paths(&paths, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// Drop trashed/deleted paths from the selection and refresh their parent
    /// branches — upstream's `outlineView.removeItems`, as a reload.
    fn forget_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            self.selected.remove(path);
            if let Some(parent) = path.parent() {
                self.reload_branch(parent, None, cx);
            }
        }
        cx.notify();
    }

    /// Reload one directory's children, then optionally select the path that
    /// was created or copied into it.
    fn reload_branch(&mut self, dir: &Path, then_select: Option<PathBuf>, cx: &mut Context<Self>) {
        if let Some(select) = then_select {
            self.pending_selection = Some(select);
        }
        let dir = dir.to_path_buf();
        cx.spawn(async move |this, cx| {
            let mut budget = usize::MAX;
            let children = read_children(&dir, &mut budget);
            this.update(cx, |pane, cx| {
                pane.insert_children(&dir, children);
                pane.settle_after_load(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// *New File* — an empty *Untitled* in the target folder, filter cleared
    /// first (upstream's `addFile`, whose 7.2.1 fix this ordering mirrors).
    fn add_file(&mut self, cx: &mut Context<Self>) {
        self.clear_filter(cx);
        let Some(folder) = self.target_folder() else {
            return;
        };
        let base = localization::t("Untitled").to_string();
        self.create_item(&folder, &base, false, cx);
    }

    /// *New Folder* — an empty *untitled folder* in the target folder.
    fn add_folder(&mut self, cx: &mut Context<Self>) {
        self.clear_filter(cx);
        let Some(folder) = self.target_folder() else {
            return;
        };
        let base = localization::t("untitled folder").to_string();
        self.create_item(&folder, &base, true, cx);
    }

    fn create_item(
        &mut self,
        folder: &Path,
        base: &str,
        is_directory: bool,
        cx: &mut Context<Self>,
    ) {
        let name = numbered_name(base, |candidate| folder.join(candidate).exists());
        let path = folder.join(&name);
        let created = if is_directory {
            std::fs::create_dir(&path)
        } else {
            std::fs::write(&path, [])
        };
        match created {
            Ok(()) => {
                // Open the folder it landed in so the new row is on screen,
                // then let the reload land the selection on it.
                if let Some(root) = &self.root {
                    let mut changed = false;
                    let mut current = Some(folder.to_path_buf());
                    while let Some(dir) = current {
                        if dir == *root {
                            break;
                        }
                        if dir.starts_with(root.as_path()) {
                            changed |= self.expanded.insert(DirNode::relative_to(root, &dir));
                        }
                        current = dir.parent().map(Path::to_path_buf);
                    }
                    if changed {
                        self.persist(cx);
                    }
                }
                self.reload_branch(folder, Some(path), cx);
            }
            Err(error) => self.say(
                localization::tf("Could not create “{}”: {}", &[&name, &error.to_string()]),
                cx,
            ),
        }
    }

    /// *Duplicate* — a copy of the single selected item, named like Finder's:
    /// *base copy*, then *base copy N*. While a filter is up only a file may
    /// be duplicated, upstream's 7.2.1 rule; the menu item hides the rest.
    fn duplicate_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected.len() != 1 {
            return;
        }
        let path = self.selected.iter().next().unwrap().clone();
        if self.is_filtering() && path.is_dir() {
            return;
        }
        let Some(parent) = path.parent().map(Path::to_path_buf) else {
            return;
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let new_name = duplicate_name(&name, |candidate| parent.join(candidate).exists());
        let destination = parent.join(&new_name);
        let copied = if path.is_dir() {
            copy_dir_recursive(&path, &destination)
        } else {
            std::fs::copy(&path, &destination).map(|_| ())
        };
        match copied {
            Ok(()) => {
                self.reload_branch(&parent, Some(destination), cx);
                // The copy's row only shows if the fresh walk matches it.
                self.rerun_filter(cx);
            }
            Err(error) => self.say(
                localization::tf("Could not duplicate “{}”: {}", &[&name, &error.to_string()]),
                cx,
            ),
        }
    }

    /// *Reveal in File Browser*: put the file on screen and select it.
    ///
    /// Upstream's `revealFile(at:)` clears the filter, selects and scrolls.
    /// A file outside the browsed folder has no node to reveal — upstream
    /// reports the miss as an error sheet, and the status bar carries the
    /// same answer here.
    pub fn reveal_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.is_filtering() {
            self.clear_filter(cx);
        }
        match self.root.clone() {
            // The pane has not followed any document yet; the file's own
            // folder becomes the stage, and the selection lands when it has
            // loaded.
            None => {
                self.load_root(path.parent().map(Path::to_path_buf), cx);
                self.pending_selection = Some(path);
            }
            Some(root) if path.starts_with(&root) => self.ensure_chain(path, cx),
            Some(_) => self.say(
                localization::t("The file is outside the browsed folder.").to_string(),
                cx,
            ),
        }
    }

    /// *Show Hidden Files* — persisted like upstream's
    /// `fileBrowserShowsHiddenFiles`.
    fn toggle_hidden_files(&mut self, cx: &mut Context<Self>) {
        self.shows_hidden_files = !self.shows_hidden_files;
        self.persist(cx);
        cx.notify();
    }

    /// *Share…* is kept for upstream parity; the system share sheet is not
    /// something GPUI can put up, so the status bar explains the miss.
    fn share_selected(&mut self, cx: &mut Context<Self>) {
        self.say(
            localization::t("Sharing is not available on this platform.").to_string(),
            cx,
        );
    }

    // ---- keyboard --------------------------------------------------------

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let rows = self.visible_rows(&root);
        if rows.is_empty() {
            return;
        }
        let position = rows
            .iter()
            .position(|row| self.selected.contains(&row.path));
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;

        // ⌘C on macOS, Ctrl+C elsewhere: copy the selected paths.
        if key == "c" && modifiers.secondary(cx) && !modifiers.shift {
            self.copy_selected(cx);
            cx.stop_propagation();
            return;
        }

        match key {
            "up" | "down" => {
                let step = if key == "up" { -1isize } else { 1isize };
                let next = match position {
                    Some(position) => {
                        (position as isize + step).clamp(0, rows.len() as isize - 1) as usize
                    }
                    None if key == "up" => rows.len() - 1,
                    None => 0,
                };
                let row = rows[next].clone();
                self.select_row(&row, modifiers.shift, false, cx);
                self.results_focus.focus(window, cx);
                cx.stop_propagation();
            }
            "left" => {
                if let Some(position) = position {
                    let row = rows[position].clone();
                    if row.is_directory && row.is_expanded {
                        self.toggle_row(&row, cx);
                    } else if let Some(parent) = row.path.parent()
                        && parent != root
                        && let Some(parent_row) = rows.iter().find(|row| row.path == parent)
                    {
                        // Left on a collapsed row selects its parent, as the
                        // outline view does.
                        let parent_row = parent_row.clone();
                        self.select_row(&parent_row, false, false, cx);
                    }
                }
                cx.stop_propagation();
            }
            "right" => {
                if let Some(position) = position {
                    let row = rows[position].clone();
                    if row.is_directory && !row.is_expanded {
                        self.toggle_row(&row, cx);
                    } else if row.is_directory {
                        // Move to the first child, as the outline view does.
                        let child = rows
                            .iter()
                            .skip(position + 1)
                            .find(|candidate| candidate.depth > row.depth)
                            .cloned();
                        if let Some(child) = child {
                            self.select_row(&child, false, false, cx);
                        }
                    }
                }
                cx.stop_propagation();
            }
            "enter" => {
                if let Some(position) = position {
                    let row = rows[position].clone();
                    if row.is_directory {
                        self.toggle_row(&row, cx);
                    } else {
                        self.open_selected(window, cx);
                    }
                }
                cx.stop_propagation();
            }
            "delete" | "backspace" => {
                if !self.selected.is_empty() {
                    self.confirm_trash(window, cx);
                }
                cx.stop_propagation();
            }
            // Space is Quick Look upstream; there is no cross-platform Quick
            // Look, so the key is left for whatever else may want it.
            _ => {}
        }
    }

    // ---- rendering -------------------------------------------------------

    fn render_rows(&self, rows: &[Row], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let pane = cx.entity().downgrade();
        let mut list = v_flex().gap_0p5();
        for row in rows {
            list = list.child(self.render_row(row, &pane, cx));
        }
        list.into_any_element()
    }

    fn render_row(
        &self,
        row: &Row,
        pane: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let accent = cx.theme().accent;
        let muted = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;
        let id = ElementId::Name(SharedString::from(format!(
            "file-browser-row:{}",
            row.relative
        )));
        let toggle_id = ElementId::Name(SharedString::from(format!(
            "file-browser-toggle:{}",
            row.relative
        )));
        let filter_on = self.is_filtering();

        // The row's text: dimmed for hidden files, secondary while filtering,
        // with the matched range bold and full-colour — upstream's
        // `viewFor tableColumn` colours.
        let label = if let Some(range) = &row.match_range {
            let (before, hit, after) = split_name(&row.name, range);
            h_flex()
                .min_w_0()
                .flex_1()
                .overflow_hidden()
                .child(div().flex_shrink_0().child(before))
                .child(
                    div()
                        .flex_shrink_0()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(foreground)
                        .child(hit),
                )
                .child(div().flex_1().min_w_0().truncate().child(after))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(row.name.clone())
                .into_any_element()
        };

        let row_color = if row.is_hidden || filter_on {
            muted
        } else {
            foreground
        };

        let row_for_click = row.clone();
        let row_for_toggle = row.clone();
        let row_for_menu = row.clone();

        h_flex()
            .id(id)
            .w_full()
            .gap_1()
            .pl(rems(row.depth as f32 * INDENT_STEP))
            .pr_1()
            .py_0p5()
            .rounded_sm()
            .text_color(row_color)
            .aria_label(row.name.clone())
            .aria_selected(row.is_selected)
            .test_support()
            .when(row.is_selected, |this| this.bg(accent))
            .hover(|this| this.bg(accent))
            // The disclosure control is a sibling of the label rather than a
            // child of it: GPUI bubbles a click up the tree, so a chevron
            // inside the clickable region would fold the row *and* select it.
            .child(
                div()
                    .w(rems(INDENT_STEP))
                    .flex_shrink_0()
                    .child(if row.is_directory {
                        Button::new(toggle_id)
                            .ghost()
                            .xsmall()
                            .icon(if row.is_expanded {
                                gpui_kit::assets::IconName::ChevronDown
                            } else {
                                gpui_kit::assets::IconName::ChevronRight
                            })
                            .accessibility_label(if row.is_expanded {
                                localization::t("Collapse")
                            } else {
                                localization::t("Expand")
                            })
                            .on_click({
                                let pane = pane.clone();
                                let row = row_for_toggle.clone();
                                move |_, _, cx| {
                                    pane.update(cx, |pane, cx| {
                                        pane.select_row(&row, false, false, cx);
                                        pane.toggle_row(&row, cx);
                                    })
                                    .ok();
                                }
                            })
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }),
            )
            .child(
                Icon::new(if row.is_directory {
                    gpui_kit::assets::IconName::Folder
                } else {
                    gpui_kit::assets::IconName::File
                })
                .xsmall()
                .flex_shrink_0(),
            )
            .child(label)
            .on_click({
                let pane = pane.clone();
                move |event, window, cx| {
                    let (shift, secondary, double) = match event {
                        ClickEvent::Mouse(mouse) => (
                            mouse.up.modifiers.shift,
                            // An explicit reborrow: the parameter's type has
                            // to stay `&mut App` for the update below.
                            mouse.up.modifiers.secondary(&*cx),
                            mouse.up.click_count >= 2,
                        ),
                        _ => (false, false, false),
                    };
                    pane.update(cx, |pane, cx| {
                        pane.results_focus.focus(window, cx);
                        if double {
                            // A double click opens a file through the
                            // workspace, which owns the tabs decision, and
                            // folds a folder — upstream's `doubleAction`.
                            pane.select_row(&row_for_click, false, false, cx);
                            if row_for_click.is_directory {
                                pane.toggle_row(&row_for_click, cx);
                            } else {
                                pane.open_selected(window, cx);
                            }
                        } else if secondary {
                            pane.select_row(&row_for_click, false, true, cx);
                        } else {
                            pane.select_row(&row_for_click, shift, false, cx);
                        }
                    })
                    .ok();
                }
            })
            .context_menu({
                let pane = pane.clone();
                move |menu, _, _| build_context_menu(&row_for_menu, filter_on, &pane, menu)
            })
            .into_any_element()
    }

    /// The footer: separator, the *add* menu, the filter field and the
    /// spinner — upstream's `footerView` stack.
    fn render_footer(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let pane = cx.entity().downgrade();
        let border = cx.theme().border;
        let searching = matches!(self.filter_state, FilterState::Typing(_));

        v_flex()
            .gap_1()
            .child(Separator::horizontal().color(border))
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .child(self.render_add_menu(&pane, cx))
                    .child(
                        Input::new(&self.filter)
                            .id("file-browser-filter")
                            .small()
                            .cleanable(true)
                            .flex_1(),
                    )
                    .when(searching, |this| {
                        this.child(
                            div()
                                .id("file-browser-searching")
                                .flex_shrink_0()
                                .aria_label(localization::t("Searching in folder…"))
                                .test_support()
                                .child(
                                    Spinner::new()
                                        .icon(gpui_kit::assets::IconName::LoaderCircle)
                                        .xsmall(),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The *+* menu: *New File* / *New Folder* in the target folder, disabled
    /// while the folder refuses writes — upstream's `isWritable` validation.
    fn render_add_menu(
        &self,
        pane: &WeakEntity<Self>,
        _cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let writable = self.target_is_writable();
        Popover::new("file-browser-add")
            .open(self.is_menu_open("add"))
            .on_open_change({
                let pane = pane.clone();
                move |open, _, cx| {
                    let open = *open;
                    pane.update(cx, |pane, cx| {
                        pane.set_menu_open("add", open);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .trigger(
                Button::new("file-browser-add-trigger")
                    .ghost()
                    .small()
                    .icon(gpui_kit::assets::IconName::Plus)
                    .accessibility_label(localization::t("Add"))
                    .tooltip(localization::t("Add")),
            )
            .content({
                let pane = pane.clone();
                move |_, _, cx| {
                    let mut content = v_flex().w(rems(10.)).gap_0p5();
                    for (id, label, icon, is_folder) in [
                        (
                            "file-browser-add-file",
                            localization::t("New File"),
                            gpui_kit::assets::IconName::FilePlus,
                            false,
                        ),
                        (
                            "file-browser-add-folder",
                            localization::t("New Folder"),
                            gpui_kit::assets::IconName::FolderPlus,
                            true,
                        ),
                    ] {
                        let row = menu_row(id, label, icon, cx);
                        // The row registers itself for the test tree and the
                        // accessibility tree either way; a folder that
                        // refuses writes goes quiet instead of clickable.
                        content = content.child(if writable {
                            row.on_click({
                                let pane = pane.clone();
                                move |_, _, cx| {
                                    pane.update(cx, |pane, cx| {
                                        pane.set_menu_open("add", false);
                                        if is_folder {
                                            pane.add_folder(cx);
                                        } else {
                                            pane.add_file(cx);
                                        }
                                    })
                                    .ok();
                                }
                            })
                            .test_support()
                            .aria_label(label)
                        } else {
                            row.test_support()
                                .aria_label(label)
                                .text_color(cx.theme().muted_foreground)
                        });
                    }
                    content
                }
            })
            .into_any_element()
    }
}

/// One clickable row inside a popover menu: an icon, a label and a hover fill.
fn menu_row(
    id: &'static str,
    label: &'static str,
    icon: gpui_kit::assets::IconName,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let accent = cx.theme().accent;
    let foreground = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    h_flex()
        .id(id)
        .w_full()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .text_sm()
        .text_color(foreground)
        .hover(move |this| this.bg(accent))
        .child(Icon::new(icon).xsmall().flex_shrink_0().text_color(muted))
        .child(div().flex_1().min_w_0().truncate().child(label))
}

/// The row's context menu: upstream's `contextMenu` items, in its order, with
/// its validation — *Open with External Editor* only for files, *Duplicate*
/// hidden for a directory while filtering.
fn build_context_menu(
    row: &Row,
    filtering: bool,
    pane: &WeakEntity<FileBrowserPane>,
    menu: gpui_kit::component::menu::PopupMenu,
) -> gpui_kit::component::menu::PopupMenu {
    let reveal_label = if cfg!(target_os = "macos") {
        localization::t("Show in Finder")
    } else {
        localization::t("Reveal in File Manager")
    };
    // The path and the writability verdict are read now, before any closure
    // is built: the menu outlives the borrow of the row.
    let path = row.path.clone();
    let writable = row.is_writable;

    let mut menu = menu
        .item(
            PopupMenuItem::new(reveal_label)
                .icon(gpui_kit::assets::IconName::FolderSearch)
                .on_click({
                    let path = path.clone();
                    move |_, _, cx| cx.reveal_path(&path)
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(localization::t("Open in New Window"))
                .icon(gpui_kit::assets::IconName::AppWindow)
                .on_click({
                    let pane = pane.clone();
                    let path = path.clone();
                    move |_, _, cx| {
                        pane.update(cx, |pane, cx| pane.open_in_new_window(path.clone(), cx))
                            .ok();
                    }
                }),
        );

    if !row.is_directory {
        menu = menu.item(
            PopupMenuItem::new(localization::t("Open with External Editor"))
                .icon(gpui_kit::assets::IconName::ExternalLink)
                .on_click({
                    let path = path.clone();
                    move |_, _, cx| cx.open_with_system(&path)
                }),
        );
    }

    menu = menu.separator().item(
        PopupMenuItem::new(localization::t("Move to Trash"))
            .icon(gpui_kit::assets::IconName::Trash)
            .disabled(!writable)
            .on_click({
                let pane = pane.clone();
                let path = path.clone();
                move |_, window, cx| {
                    pane.update(cx, |pane, cx| {
                        pane.selected.clear();
                        pane.selected.insert(path.clone());
                        pane.confirm_trash(window, cx);
                    })
                    .ok();
                }
            }),
    );

    // Upstream hides *Duplicate* for the one case it cannot carry out — a
    // directory while filtering — rather than disabling it.
    if !filtering || !row.is_directory {
        menu = menu.item(
            PopupMenuItem::new(localization::t("Duplicate"))
                .icon(gpui_kit::assets::IconName::Copy)
                .on_click({
                    let pane = pane.clone();
                    let path = path.clone();
                    move |_, _, cx| {
                        pane.update(cx, |pane, cx| {
                            pane.selected.clear();
                            pane.selected.insert(path.clone());
                            pane.duplicate_selected(cx);
                        })
                        .ok();
                    }
                }),
        );
    }

    menu = menu
        .separator()
        .item(
            PopupMenuItem::new(localization::t("New File"))
                .icon(gpui_kit::assets::IconName::FilePlus)
                .disabled(!writable)
                .on_click({
                    let pane = pane.clone();
                    let path = path.clone();
                    move |_, _, cx| {
                        pane.update(cx, |pane, cx| {
                            pane.selected.clear();
                            pane.selected.insert(path.clone());
                            pane.add_file(cx);
                        })
                        .ok();
                    }
                }),
        )
        .item(
            PopupMenuItem::new(localization::t("New Folder"))
                .icon(gpui_kit::assets::IconName::FolderPlus)
                .disabled(!writable)
                .on_click({
                    let pane = pane.clone();
                    let path = path.clone();
                    move |_, _, cx| {
                        pane.update(cx, |pane, cx| {
                            pane.selected.clear();
                            pane.selected.insert(path.clone());
                            pane.add_folder(cx);
                        })
                        .ok();
                    }
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(localization::t("Share…"))
                .icon(gpui_kit::assets::IconName::Share)
                .on_click({
                    let pane = pane.clone();
                    move |_, _, cx| {
                        pane.update(cx, |pane, cx| pane.share_selected(cx)).ok();
                    }
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(localization::t("Show Hidden Files"))
                .icon(gpui_kit::assets::IconName::Eye)
                .on_click({
                    let pane = pane.clone();
                    move |_, _, cx| {
                        pane.update(cx, |pane, cx| pane.toggle_hidden_files(cx))
                            .ok();
                    }
                }),
        );
    menu
}

/// Split a name at the matched range for the highlight rendering. The range
/// comes from [`contains_ignore_case`], so the boundaries are character ones.
fn split_name(name: &str, range: &Range<usize>) -> (String, String, String) {
    let end = range.end.min(name.len());
    let start = range.start.min(end);
    (
        name[..start].to_string(),
        name[start..end].to_string(),
        name[end..].to_string(),
    )
}

impl Render for FileBrowserPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_document(cx);

        let muted = cx.theme().muted_foreground;
        let body: gpui_kit::AnyElement = match self.root.clone() {
            None => v_flex()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(localization::t("No folder — open a document")),
                )
                .into_any_element(),
            Some(root) => {
                let rows = self.visible_rows(&root);
                if rows.is_empty() {
                    match self.active_query() {
                        Some(_) => div()
                            .id("file-browser-no-results")
                            .test_support()
                            .child(overlay(
                                gpui_kit::assets::IconName::Search,
                                localization::t("No Filter Results"),
                                None,
                                cx,
                            ))
                            .into_any_element(),
                        None => div().into_any_element(),
                    }
                } else {
                    self.render_rows(&rows, cx)
                }
            }
        };

        v_flex()
            .h_full()
            .min_h_0()
            .gap_2()
            .child(
                div()
                    .id("file-browser-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_focus(&self.results_focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        this.on_key_down(event, window, cx);
                    }))
                    .child(body),
            )
            .child(self.render_footer(cx))
    }
}

impl Focusable for FileBrowserPane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.results_focus.clone()
    }
}

/// The overlay that stands in for the list when a filter matched nothing —
/// upstream's centred *No Filter Results* label.
fn overlay(
    icon: gpui_kit::assets::IconName,
    title: &'static str,
    description: Option<String>,
    cx: &Context<FileBrowserPane>,
) -> gpui_kit::AnyElement {
    let mut header = EmptyHeader::new()
        .media(EmptyMedia::new().child(Icon::new(icon).small()))
        .title(EmptyTitle::new().child(title));
    if let Some(description) = description {
        header = header.description(EmptyDescription::new().child(description));
    }
    Empty::new()
        .header(header)
        .py_6()
        .text_color(cx.theme().muted_foreground)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::{
        DirNode, FilterMatches, RowView, compare_names, compute_matches, contains_ignore_case,
        duplicate_name, flatten_rows, numbered_name, sort_children, split_extension,
        top_level_paths,
    };
    use std::cmp::Ordering;
    use std::collections::{BTreeSet, HashSet};
    use std::path::{Path, PathBuf};

    /// A leaf builder for in-memory forests.
    fn leaf(path: &str) -> DirNode {
        DirNode::leaf(PathBuf::from(path), false)
    }

    /// A folder builder for in-memory forests. An in-memory node never hits
    /// the file system, so the constructor's metadata probe is skipped by
    /// handing the children in directly.
    fn folder(path: &str, children: Vec<DirNode>) -> DirNode {
        let mut node = DirNode::leaf(PathBuf::from(path), true);
        node.children = Some(children);
        node
    }

    #[test]
    fn names_compare_case_insensitively_and_numbers_numerically() {
        assert_eq!(compare_names("a", "B"), Ordering::Less);
        assert_eq!(compare_names("B", "a"), Ordering::Greater);
        assert_eq!(compare_names("file2", "file10"), Ordering::Less);
        assert_eq!(compare_names("file10", "file2"), Ordering::Greater);
        assert_eq!(compare_names("same", "same"), Ordering::Equal);
        assert_eq!(compare_names("", "a"), Ordering::Less);
        // A digit run sorts before a letter at the same position.
        assert_eq!(compare_names("2", "a"), Ordering::Less);
        // "A2" sorts after "a": the number wins over the stem.
        assert_eq!(compare_names("a", "a2"), Ordering::Less);
        // The case-insensitive pass cannot separate these; the byte tiebreak
        // keeps the order deterministic.
        assert_eq!(compare_names("A", "a"), Ordering::Less);
        assert_eq!(compare_names("a", "A"), Ordering::Greater);
    }

    #[test]
    fn folders_sort_before_files_regardless_of_name() {
        let mut nodes = vec![leaf("/r/z.txt"), folder("/r/a", vec![])];
        sort_children(&mut nodes);
        assert!(nodes[0].is_directory, "the folder comes first");
        assert_eq!(nodes[0].name, "a");
        assert_eq!(nodes[1].name, "z.txt");
    }

    #[test]
    fn children_sort_folders_first_then_naturally() {
        let mut nodes = vec![
            leaf("/r/B.md"),
            leaf("/r/a.md"),
            leaf("/r/item10.txt"),
            leaf("/r/item2.txt"),
            folder("/r/z", vec![]),
        ];
        sort_children(&mut nodes);
        let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
        assert_eq!(names, ["z", "a.md", "B.md", "item2.txt", "item10.txt"]);
    }

    #[test]
    fn the_match_range_lands_on_character_boundaries() {
        assert_eq!(contains_ignore_case("notes.txt", "TXT"), Some(6..9));
        // A combining mark is one character; the scan never splits it, and
        // the range is in bytes — "x" sits at 3 after the two-byte mark.
        assert_eq!(contains_ignore_case("e\u{301}x", "x"), Some(3..4));
        assert_eq!(contains_ignore_case("abc", ""), None);
        assert_eq!(contains_ignore_case("abc", "abcd"), None);
    }

    #[test]
    fn filtering_marks_direct_matches_and_their_ancestors() {
        let tree = vec![
            folder(
                "/r/src",
                vec![leaf("/r/src/notes.md"), leaf("/r/src/other.md")],
            ),
            leaf("/r/readme"),
        ];
        let mut matches = FilterMatches::default();
        compute_matches(&tree, "NOTE", &mut matches);
        assert!(matches.direct(Path::new("/r/src/notes.md")));
        assert!(!matches.direct(Path::new("/r/src/other.md")));
        assert!(matches.descendants.contains(Path::new("/r/src")));
        assert!(!matches.direct(Path::new("/r/readme")));
    }

    #[test]
    fn the_filtered_tree_shows_matched_parents_expanded_and_matched_whole() {
        let tree = vec![
            folder(
                "/r/src",
                vec![
                    folder("/r/src/deep", vec![leaf("/r/src/deep/needle.txt")]),
                    leaf("/r/src/other.md"),
                ],
            ),
            leaf("/r/readme"),
        ];
        let mut matches = FilterMatches {
            query: "needle".to_string(),
            ..FilterMatches::default()
        };
        compute_matches(&tree, "needle", &mut matches);

        let mut rows = Vec::new();
        let view = RowView {
            root: Path::new("/r"),
            shows_hidden: false,
            expanded: &HashSet::new(),
            selected: &BTreeSet::new(),
            filter: Some(&matches),
        };
        flatten_rows(&tree, &view, 0, false, &mut rows);
        let paths: Vec<&str> = rows.iter().map(|row| row.relative.as_str()).collect();
        // The match's ancestors are expanded and the unmatched sibling is
        // hidden; everything below the matched folder shows whole.
        assert_eq!(paths, ["src", "src/deep", "src/deep/needle.txt"]);
        assert!(rows[0].is_expanded, "a folder with a match stays expanded");
        assert_eq!(rows[2].match_range, Some(0..6), "the match is highlighted");
    }

    #[test]
    fn filtering_hides_hidden_files_and_plain_expansion_stays_put() {
        let tree = vec![folder(
            "/r/dir",
            vec![leaf("/r/dir/.secret"), leaf("/r/dir/open.txt")],
        )];
        let mut matches = FilterMatches::default();
        compute_matches(&tree, "txt", &mut matches);

        let mut rows = Vec::new();
        let view = RowView {
            root: Path::new("/r"),
            shows_hidden: false,
            expanded: &HashSet::new(),
            selected: &BTreeSet::new(),
            filter: Some(&matches),
        };
        flatten_rows(&tree, &view, 0, false, &mut rows);
        assert_eq!(
            rows.len(),
            2,
            "the hidden file stays hidden while filtering"
        );

        // Without a filter, nothing shows until its folder is expanded.
        let mut rows = Vec::new();
        let view = RowView {
            root: Path::new("/r"),
            shows_hidden: false,
            expanded: &HashSet::new(),
            selected: &BTreeSet::new(),
            filter: None,
        };
        flatten_rows(&tree, &view, 0, false, &mut rows);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].is_expanded);

        let expanded = HashSet::from(["dir".to_string()]);
        let mut rows = Vec::new();
        let view = RowView {
            root: Path::new("/r"),
            shows_hidden: true,
            expanded: &expanded,
            selected: &BTreeSet::new(),
            filter: None,
        };
        flatten_rows(&tree, &view, 0, false, &mut rows);
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["dir", ".secret", "open.txt"]);
    }

    #[test]
    fn duplicates_name_like_finder() {
        let taken = |name: &str| name == "a copy.txt";
        assert_eq!(duplicate_name("a.txt", |_| false), "a copy.txt");
        assert_eq!(duplicate_name("a.txt", taken), "a copy 2.txt");
        let taken2 = |name: &str| name == "a copy 2.txt" || name == "a copy.txt";
        assert_eq!(duplicate_name("a copy 2.txt", taken2), "a copy 3.txt");
        // A name with no extension duplicates whole.
        assert_eq!(duplicate_name("Makefile", |_| false), "Makefile copy");
        // A leading dot is a stem, not an extension marker.
        assert_eq!(duplicate_name(".gitignore", |_| false), ".gitignore copy");
    }

    #[test]
    fn new_items_number_from_two() {
        let taken = |name: &str| name == "Untitled";
        assert_eq!(numbered_name("Untitled", |_| false), "Untitled");
        assert_eq!(numbered_name("Untitled", taken), "Untitled 2");
        let taken2 = |name: &str| name == "untitled folder" || name == "untitled folder 2";
        assert_eq!(
            numbered_name("untitled folder", taken2),
            "untitled folder 3"
        );
    }

    #[test]
    fn the_extension_split_matches_foundation() {
        assert_eq!(split_extension("a.txt"), ("a", Some(".txt")));
        assert_eq!(
            split_extension("archive.tar.gz"),
            ("archive.tar", Some(".gz"))
        );
        assert_eq!(split_extension("Makefile"), ("Makefile", None));
        assert_eq!(split_extension(".hidden"), (".hidden", None));
    }

    #[test]
    fn trashing_keeps_only_the_top_most_paths() {
        let mut selected = BTreeSet::new();
        selected.insert(PathBuf::from("/r/a"));
        selected.insert(PathBuf::from("/r/a/inner"));
        selected.insert(PathBuf::from("/r/a/inner/deep.txt"));
        selected.insert(PathBuf::from("/r/b"));
        let kept = top_level_paths(&selected);
        assert_eq!(kept, vec![PathBuf::from("/r/a"), PathBuf::from("/r/b")]);
    }

    /// The expansion set round-trips through the settings file: a sorted Vec
    /// of relative paths on disk, a HashSet in the pane — and a settings file
    /// written before these fields existed still loads.
    #[test]
    fn expansion_and_hidden_files_survive_a_settings_round_trip() {
        use crate::settings::Settings;

        let settings = Settings {
            file_browser_expanded_items: vec!["src".to_string(), "src/deep".to_string()],
            file_browser_shows_hidden_files: true,
            ..Settings::default()
        };

        let json = serde_json::to_string(&settings).expect("settings serialize");
        let loaded: Settings = serde_json::from_str(&json).expect("settings deserialize");
        assert_eq!(
            loaded.file_browser_expanded_items,
            vec!["src".to_string(), "src/deep".to_string()]
        );
        assert!(loaded.file_browser_shows_hidden_files);

        let old: Settings =
            serde_json::from_str("{}").expect("an empty file falls back to defaults");
        assert!(old.file_browser_expanded_items.is_empty());
        assert!(!old.file_browser_shows_hidden_files);
    }
}
