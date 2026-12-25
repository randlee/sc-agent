use crate::cli::Query;
use sc_agent_types::Error;
use serde_json::{Value, json};
use sitr::parser_error;
use std::path::{Path, PathBuf};

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|e| file_error(path, e))
}
fn file_error(path: &Path, cause: impl std::fmt::Display) -> Error {
    sc_agent_types::error(
        "treesitter.file_read",
        format!("{}: {cause}", path.display()),
    )
}
fn usage(message: impl std::fmt::Display) -> Error {
    sc_agent_types::error("treesitter.usage", message)
}
fn language_of(path: &Path) -> Option<&'static str> {
    sc_treesitter::language_of(path.extension()?.to_str()?)
}
/// Source files under the paths, each with its language.
fn files(paths: &[PathBuf], only: Option<&str>) -> Result<Vec<(PathBuf, &'static str)>, Error> {
    let mut found = Vec::new();
    let wanted = |language: &str| only.is_none_or(|only| only == language);
    for path in paths {
        if !path.is_dir() {
            let language = language_of(path)
                .ok_or_else(|| usage(format!("{}: unsupported extension", path.display())))?;
            if wanted(language) {
                found.push((path.clone(), language));
            }
            continue;
        }
        let mut directory_files = Vec::new();
        let walk = ignore::WalkBuilder::new(path)
            .ignore(false)
            .git_global(false)
            .git_exclude(false)
            .build();
        for entry in walk {
            let entry = entry.map_err(|e| file_error(path, e))?;
            if let Some(language) = language_of(entry.path())
                && wanted(language)
                && entry.file_type().is_some_and(|kind| kind.is_file())
            {
                directory_files.push((entry.into_path(), language));
            }
        }
        directory_files.sort_unstable();
        found.extend(directory_files);
    }
    if found.is_empty() {
        return Err(usage("no source files in a supported language"));
    }
    Ok(found)
}
/// Run one query over every file and add its path to each match.
pub fn search(arguments: Query) -> Result<Value, Error> {
    let text = match &arguments.query_file {
        Some(path) => Some(read(path)?),
        None => arguments.query,
    };
    let (name, paths) = match (&text, arguments.arguments.split_first()) {
        (None, Some((name, paths))) => (name.to_string_lossy(), paths),
        _ => ("".into(), arguments.arguments.as_slice()),
    };
    if let Some(language) = &arguments.language {
        sc_treesitter::language(language).map_err(parser_error)?;
    }
    if paths.is_empty() {
        return Err(usage("give at least one file or directory"));
    }
    let files = files(paths, arguments.language.as_deref())?;
    let mixed = files
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if a.1 != b.1));
    if text.is_some() && mixed {
        return Err(usage("the paths hold several languages; pass --language"));
    }
    let mut results = Vec::new();
    let mut unknown = None;
    let mut ran = false;
    for (path, language) in files {
        let query = match &text {
            Some(text) => text.as_str(),
            None => match sc_treesitter::predefined_text(language, &name) {
                Ok(text) => text,
                Err(error) => {
                    unknown = Some(error);
                    continue;
                }
            },
        };
        ran = true;
        let grammar = sc_treesitter::language(language).map_err(parser_error)?;
        let shown = path
            .to_str()
            .ok_or_else(|| file_error(&path, "path is not UTF-8"))?;
        let source = read(&path)?;
        for found in sc_treesitter::matches(&grammar, &source, query).map_err(parser_error)? {
            let captures = found.captures.iter().map(|(name, span)| {
                json!({
                    "name": name, "lines": span.lines, "columns": span.columns, "text": span.text
                })
            });
            results.push(json!({
                "path": shown, "lines": found.span.lines, "text": found.span.text,
                "captures": captures.collect::<Vec<_>>()
            }));
        }
    }
    match unknown {
        Some(error) if !ran => Err(parser_error(error)),
        _ => Ok(json!(results)),
    }
}
