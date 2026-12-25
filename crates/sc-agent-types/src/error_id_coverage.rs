#![cfg(test)]
use super::ERROR_IDS;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

const SOURCE_FILES: &[(&str, &str)] = &[
    ("decidr/src/cli.rs", include_str!("../../decidr/src/cli.rs")),
    (
        "decidr/src/main.rs",
        include_str!("../../decidr/src/main.rs"),
    ),
    (
        "sc-agent-config/src/constants.rs",
        include_str!("../../sc-agent-config/src/constants.rs"),
    ),
    (
        "sc-agent-config/src/lib.rs",
        include_str!("../../sc-agent-config/src/lib.rs"),
    ),
    (
        "sc-agent-http/src/lib.rs",
        include_str!("../../sc-agent-http/src/lib.rs"),
    ),
    (
        "sc-agent-log/src/lib.rs",
        include_str!("../../sc-agent-log/src/lib.rs"),
    ),
    (
        "sc-agent-log/src/python.rs",
        include_str!("../../sc-agent-log/src/python.rs"),
    ),
    (
        "sc-agent-py/src/decidr.rs",
        include_str!("../../sc-agent-py/src/decidr.rs"),
    ),
    (
        "sc-agent-py/src/decidr/constants.rs",
        include_str!("../../sc-agent-py/src/decidr/constants.rs"),
    ),
    (
        "sc-agent-py/src/lib.rs",
        include_str!("../../sc-agent-py/src/lib.rs"),
    ),
    (
        "sc-agent-root/src/constants.rs",
        include_str!("../../sc-agent-root/src/constants.rs"),
    ),
    (
        "sc-agent-root/src/doctor.rs",
        include_str!("../../sc-agent-root/src/doctor.rs"),
    ),
    (
        "sc-agent-root/src/lib.rs",
        include_str!("../../sc-agent-root/src/lib.rs"),
    ),
    (
        "sc-agent-root/src/planning.rs",
        include_str!("../../sc-agent-root/src/planning.rs"),
    ),
    (
        "sc-agent-root/src/secrets.rs",
        include_str!("../../sc-agent-root/src/secrets.rs"),
    ),
    (
        "sc-agent-schema/src/constants.rs",
        include_str!("../../sc-agent-schema/src/constants.rs"),
    ),
    (
        "sc-agent-schema/src/lib.rs",
        include_str!("../../sc-agent-schema/src/lib.rs"),
    ),
    (
        "sc-agent-schema/src/python.rs",
        include_str!("../../sc-agent-schema/src/python.rs"),
    ),
    (
        "sc-agent-sqlite/src/lib.rs",
        include_str!("../../sc-agent-sqlite/src/lib.rs"),
    ),
    (
        "sc-agent-sqlite/src/log.rs",
        include_str!("../../sc-agent-sqlite/src/log.rs"),
    ),
    (
        "sc-agent-sqlite/src/log/tests.rs",
        include_str!("../../sc-agent-sqlite/src/log/tests.rs"),
    ),
    (
        "sc-agent-sqlite/src/upgrade_tests.rs",
        include_str!("../../sc-agent-sqlite/src/upgrade_tests.rs"),
    ),
    (
        "sc-agent-types/src/constants.rs",
        include_str!("constants.rs"),
    ),
    (
        "sc-agent-types/src/error_id_coverage.rs",
        include_str!("error_id_coverage.rs"),
    ),
    ("sc-agent-types/src/lib.rs", include_str!("lib.rs")),
    (
        "sc-agent/src/lib.rs",
        include_str!("../../sc-agent/src/lib.rs"),
    ),
    (
        "sc-anthropic/src/constants.rs",
        include_str!("../../sc-anthropic/src/constants.rs"),
    ),
    (
        "sc-anthropic/src/lib.rs",
        include_str!("../../sc-anthropic/src/lib.rs"),
    ),
    (
        "sc-decision-runner/src/constants.rs",
        include_str!("../../sc-decision-runner/src/constants.rs"),
    ),
    (
        "sc-decision-runner/src/lib.rs",
        include_str!("../../sc-decision-runner/src/lib.rs"),
    ),
    (
        "sc-decision-runner/src/validation.rs",
        include_str!("../../sc-decision-runner/src/validation.rs"),
    ),
    (
        "sc-decision-runner/src/tests.rs",
        include_str!("../../sc-decision-runner/src/tests.rs"),
    ),
    (
        "sc-decision-systemone/src/constants.rs",
        include_str!("../../sc-decision-systemone/src/constants.rs"),
    ),
    (
        "sc-decision-systemone/src/lib.rs",
        include_str!("../../sc-decision-systemone/src/lib.rs"),
    ),
    (
        "sc-llm/src/constants.rs",
        include_str!("../../sc-llm/src/constants.rs"),
    ),
    ("sc-llm/src/lib.rs", include_str!("../../sc-llm/src/lib.rs")),
    (
        "sc-llm/src/tests.rs",
        include_str!("../../sc-llm/src/tests.rs"),
    ),
    (
        "sc-openai/src/constants.rs",
        include_str!("../../sc-openai/src/constants.rs"),
    ),
    (
        "sc-openai/src/lib.rs",
        include_str!("../../sc-openai/src/lib.rs"),
    ),
    (
        "sc-treesitter/src/constants.rs",
        include_str!("../../sc-treesitter/src/constants.rs"),
    ),
    (
        "sc-treesitter/src/lib.rs",
        include_str!("../../sc-treesitter/src/lib.rs"),
    ),
    ("sitr/src/cli.rs", include_str!("../../sitr/src/cli.rs")),
    ("sitr/src/lib.rs", include_str!("../../sitr/src/lib.rs")),
    ("sitr/src/main.rs", include_str!("../../sitr/src/main.rs")),
    (
        "sitr/src/python.rs",
        include_str!("../../sitr/src/python.rs"),
    ),
    (
        "sitr/src/search.rs",
        include_str!("../../sitr/src/search.rs"),
    ),
];

// Tokenize enough Rust to ignore comments, strings containing code and cfg(test) modules.
fn tokens(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        if c == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for ch in chars.by_ref() {
                if ch == '\n' {
                    break;
                }
            }
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut depth = 1;
            let mut prev = ' ';
            for ch in chars.by_ref() {
                if prev == '/' && ch == '*' {
                    depth += 1;
                }
                if prev == '*' && ch == '/' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                prev = ch;
            }
        } else if c == 'r' && {
            let mut look = chars.clone();
            while look.peek() == Some(&'#') {
                look.next();
            }
            look.peek() == Some(&'"')
        } {
            let mut hashes = 0;
            while chars.peek() == Some(&'#') {
                chars.next();
                hashes += 1;
            }
            chars.next();
            let mut raw = String::new();
            while let Some(ch) = chars.next() {
                if ch == '"' && {
                    let mut look = chars.clone();
                    (0..hashes).all(|_| look.next() == Some('#'))
                } {
                    for _ in 0..hashes {
                        chars.next();
                    }
                    break;
                }
                raw.push(ch);
            }
            out.push(format!("\"{raw}\""));
        } else if c == '\'' && {
            let mut look = chars.clone();
            let first = look.next();
            if first == Some('\\') {
                look.next();
            }
            first.is_some() && look.next() == Some('\'')
        } {
            let first = chars.next();
            if first == Some('\\') {
                chars.next();
            }
            chars.next();
        } else if c == '"' {
            let mut s = String::from('"');
            let mut escaped = false;
            for ch in chars.by_ref() {
                s.push(ch);
                if ch == '"' && !escaped {
                    break;
                }
                escaped = ch == '\\' && !escaped;
            }
            out.push(s);
        } else if c.is_ascii_alphabetic() || c == '_' {
            let mut s = c.to_string();
            while chars
                .peek()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            {
                if let Some(ch) = chars.next() {
                    s.push(ch);
                }
            }
            out.push(s);
        } else {
            out.push(c.to_string());
        }
    }
    out
}

fn production(tokens: &[String]) -> Vec<String> {
    if tokens.starts_with(&[
        "#".into(),
        "!".into(),
        "[".into(),
        "cfg".into(),
        "(".into(),
        "test".into(),
        ")".into(),
        "]".into(),
    ]) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i..].starts_with(&[
            "#".into(),
            "[".into(),
            "cfg".into(),
            "(".into(),
            "test".into(),
            ")".into(),
            "]".into(),
        ]) {
            i += 7;
            while i < tokens.len() && tokens[i] != "{" && tokens[i] != ";" {
                i += 1;
            }
            if i < tokens.len() && tokens[i] == "{" {
                let mut depth = 1;
                i += 1;
                while i < tokens.len() && depth > 0 {
                    if tokens[i] == "{" {
                        depth += 1;
                    }
                    if tokens[i] == "}" {
                        depth -= 1;
                    }
                    i += 1;
                }
            } else {
                i += 1;
            }
        } else {
            out.push(tokens[i].clone());
            i += 1;
        }
    }
    out
}

fn collect_rust_sources(
    root: &Path,
    directory: &Path,
    sources: &mut BTreeSet<String>,
) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rust_sources(root, &path, sources)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let relative = path
                .strip_prefix(root)
                .expect("source path is under crates")
                .to_string_lossy()
                .replace('\\', "/");
            sources.insert(relative);
        }
    }
    Ok(())
}

#[test]
fn production_error_ids_are_registered() {
    let crates_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(1)
        .expect("sc-agent-types lives directly under crates");
    let workspace = crates_root
        .parent()
        .expect("crates directory lives under workspace root");
    let mut disk_sources = BTreeSet::new();
    for crate_entry in fs::read_dir(crates_root).expect("read crates directory") {
        let source_dir = crate_entry.expect("read crate entry").path().join("src");
        if source_dir.is_dir() {
            collect_rust_sources(crates_root, &source_dir, &mut disk_sources)
                .expect("walk Rust source files under crates/*/src");
        }
    }
    let included_sources = SOURCE_FILES
        .iter()
        .map(|(path, _)| (*path).to_owned())
        .collect::<BTreeSet<_>>();
    let unlisted = disk_sources
        .difference(&included_sources)
        .cloned()
        .collect::<Vec<_>>();
    let missing = included_sources
        .difference(&disk_sources)
        .cloned()
        .collect::<Vec<_>>();
    assert!(
        unlisted.is_empty() && missing.is_empty(),
        "SOURCE_FILES must match crates/*/src/**/*.rs; unlisted: {unlisted:?}; missing: {missing:?}; workspace: {}",
        workspace.display()
    );

    let sources: Vec<_> = SOURCE_FILES
        .iter()
        .map(|(path, source)| (*path, production(&tokens(source))))
        .collect();
    let mut constants: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, ts) in &sources {
        for t in ts.windows(7) {
            if t[0] == "const"
                && t[2] == ":"
                && t[3] == "&"
                && t[4] == "str"
                && t[5] == "="
                && t[6].starts_with('"')
            {
                let value = t[6].trim_matches('"').to_owned();
                constants.entry(t[1].clone()).or_default().push(value);
            }
        }
    }
    let mut checked = 0;
    for (path, ts) in &sources {
        for i in 0..ts.len().saturating_sub(2) {
            if ts[i] != "error"
                || ts[i + 1] != "("
                || (i > 0 && ["fn", ".", "["].contains(&ts[i - 1].as_str()))
            {
                continue;
            }
            let arg = &ts[i + 2];
            let id = if arg.starts_with('"') {
                Some(arg.trim_matches('"'))
            } else if arg.chars().any(|c| c.is_ascii_uppercase())
                && arg
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                {
                    let values = constants.get(arg).unwrap_or_else(|| {
                        panic!("unresolved error id constant {arg} in {}", path)
                    });
                    let first = &values[0];
                    assert!(
                        values.iter().all(|value| value == first),
                        "ambiguous error id constant {arg}"
                    );
                    Some(first.as_str())
                }
            } else {
                None
            }; // Dynamic IDs are passed through and cannot be resolved by source inspection.
            if let Some(id) = id {
                assert!(
                    ERROR_IDS.iter().any(|(known, _, _)| *known == id),
                    "unregistered error id {id:?} in {}",
                    path
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no production error calls were inspected");
}

#[test]
fn scanner_keeps_production_calls_and_ignores_test_modules_and_literals() {
    let source = r####"
        fn code() { error("valid.id", "text"); let _ = r#"error("ignored.id", 1)"#; }
        #[cfg(test)] mod test_only { fn example() { error("fixture.id", "text"); } }
        fn more() { error(AN_ERROR_ID, "text"); }
    "####;
    let parsed = production(&tokens(source));
    assert!(parsed.iter().any(|token| token == "\"valid.id\""));
    assert!(parsed.iter().any(|token| token == "AN_ERROR_ID"));
    assert!(!parsed.iter().any(|token| token == "\"fixture.id\""));
    assert!(
        !parsed
            .windows(3)
            .any(|part| part == ["error", "(", "\"ignored.id\""])
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "unregistered error id: tests.unregistered")]
fn unregistered_error_id_panics() {
    let _ = super::error("tests.unregistered", "test");
}

#[test]
fn registered_error_actions_are_specific() {
    for (id, _, action) in ERROR_IDS {
        assert_ne!(
            *action,
            super::ERROR_ACTION,
            "generic recovery action for {id}"
        );
        assert_ne!(*action, "Retry later.", "generic retry action for {id}");
        assert!(!action.trim().is_empty(), "empty recovery action for {id}");
    }
}
