//! Assembled "about" content: bio, philosophy, contact and projects.
//!
//! [`ABOUT_OUTPUT`] is composed at first access from four embedded text
//! files plus a **directory-scanned projects section**. Projects live in
//! `static/projects/<dir>/` as folder-per-project, each optionally
//! containing `name.txt`, `stack.txt` and `desc.txt`:
//!
//! - Adding a project requires no code change: create a folder with the
//!   metadata files, rebuild. The folder name is the fallback display
//!   name when `name.txt` is missing or empty.
//! - Empty fields are dropped by the formatter, so a project with only
//!   `desc.txt` renders a single clean block.
//!
//! Ordering follows `include_dir!` enumeration order (alphabetical by
//! path), not insertion order — rename folders to reorder.

use include_dir::{include_dir, Dir};
use std::sync::LazyLock;

use crate::handlers::{
    structs::{SectionContent, Project},
    formatters::format_section,
};

/// Bio text, embedded from `static/about.txt`.
const ABOUT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/about.txt"));
/// Philosophy text, embedded from `static/philosophy.txt`.
const PHILOSOPHY: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/philosophy.txt"));
/// Contact text, embedded from `static/contact.txt`.
const CONTACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/static/contact.txt"));

/// All project folders embedded from `static/projects` at build time.
static PROJECTS_DIR: Dir = include_dir!("static/projects");

/// Parsed project entries, built once on first access.
static DYNAMIC_PROJECTS: LazyLock<Vec<Project>> = LazyLock::new(|| {
    let mut projects = Vec::new();

    for entry in PROJECTS_DIR.dirs() {
        // Folder name doubles as fallback display name.
        let folder_name = entry.path()
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("projeto");

        let name  = read_field(entry, "name.txt").unwrap_or(folder_name);
        let stack = read_field(entry, "stack.txt").unwrap_or("");
        let desc  = read_field(entry, "desc.txt").unwrap_or("");

        projects.push(Project { name, stack, desc });
    }

    projects
});

/// Fully rendered about page in terminal layout, generated once.
pub static ABOUT_OUTPUT: LazyLock<String> = LazyLock::new(|| {
    let projects_body = format_section(&DYNAMIC_PROJECTS);

    let sections = &[
        SectionContent { title: "Sobre mim", content: ABOUT },
        SectionContent { title: "Projetos", content: &projects_body },
        SectionContent { title: "Filosofia", content: PHILOSOPHY },
        SectionContent { title: "Contato", content: CONTACT },
    ];

    format_section(sections)
});

/// Reads and trims a metadata file from an embedded project directory.
///
/// Returns `None` when the file is absent, not valid UTF-8, or blank
/// after trimming — letting callers distinguish "missing" from "empty"
/// and apply their fallback chain.
fn read_field(entry: &Dir<'static>, file_name: &str) -> Option<&'static str> {
    entry.files()
        .find(|f| f.path().file_name().and_then(|n| n.to_str()) == Some(file_name))
        .and_then(|f| f.contents_utf8())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}