#![cfg(test)]
use super::ERROR_IDS;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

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

fn source_files(path: &Path, files: &mut Vec<PathBuf>) {
    for item in fs::read_dir(path).expect("read source directory") {
        let path = item.expect("source entry").path();
        if path.is_dir() {
            source_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path
                .file_name()
                .is_some_and(|n| n != "tests.rs" && n != "error_id_coverage.rs")
        {
            files.push(path);
        }
    }
}

#[test]
fn production_error_ids_are_registered() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates directory");
    let mut files = Vec::new();
    for crate_dir in fs::read_dir(root).expect("read crates") {
        let src = crate_dir.expect("crate entry").path().join("src");
        if src.is_dir() {
            source_files(&src, &mut files);
        }
    }
    let sources: Vec<_> = files
        .iter()
        .map(|p| {
            (
                p,
                production(&tokens(&fs::read_to_string(p).expect("read Rust source"))),
            )
        })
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
                        panic!("unresolved error id constant {arg} in {}", path.display())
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
                    path.display()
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
