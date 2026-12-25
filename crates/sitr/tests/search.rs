use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

/// A path found by walking a directory uses the separator of the platform.
fn native(path: &str) -> String {
    path.replace('/', std::path::MAIN_SEPARATOR_STR)
}

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sitr-search-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn write(&self, path: &str, data: impl AsRef<[u8]>) -> TestResult<()> {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().ok_or("fixture has no parent")?)?;
        fs::write(path, data)?;
        Ok(())
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sitr"));
        command.current_dir(&self.0).env("SITR_LOG_ROOT", &self.0);
        command
    }

    fn run(&self, arguments: &[&str], code: i32) -> TestResult<Value> {
        let output = self.command().args(arguments).output()?;
        assert_eq!(
            output.status.code(),
            Some(code),
            "{arguments:?}: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    fn paths(&self, arguments: &[&str]) -> TestResult<Vec<String>> {
        self.run(arguments, 0)?
            .get("value")
            .and_then(Value::as_array)
            .ok_or("expected match array")?
            .iter()
            .map(|row| {
                row.get("path")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| "match has no path".into())
            })
            .collect()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn query_text_and_file_preserve_exact_matches_and_predicates() -> TestResult<()> {
    let root = Sandbox::new()?;
    root.write("input.rs", "pub struct Keep;\r\nstruct Drop;\r\n")?;
    let query = r#"((struct_item name: (type_identifier) @name) @item (#eq? @name "Keep"))"#;
    root.write("query.scm", query)?;
    let expected = json!({"ok":true,"value":[{
        "path":"input.rs","lines":[1,1],"text":["pub struct Keep;"],
        "captures":[{"name":"name","lines":[1,1],"columns":[12,15],"text":["Keep"]}]
    }]});
    assert_eq!(
        root.run(&["query", "--query", query, "input.rs"], 0)?,
        expected
    );
    assert_eq!(
        root.run(&["query", "--query-file", "query.scm", "input.rs"], 0)?,
        expected
    );
    let duplicate = "(struct_item) @item\n(struct_item) @item";
    let rows = root.run(&["query", "--query", duplicate, "input.rs"], 0)?;
    let rows = rows["value"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], rows[1]);
    assert_eq!(rows[0]["captures"], json!([]));
    Ok(())
}

#[test]
fn infers_grammars_and_filters_files_and_directories() -> TestResult<()> {
    let root = Sandbox::new()?;
    root.write("src/b.py", "def func():\n    pass\n")?;
    root.write("src/a.rs", "fn func() -> TestResult<()> {}")?;
    assert_eq!(
        root.paths(&["query", "functions", "src"])?,
        [native("src/a.rs"), native("src/b.py")]
    );
    assert_eq!(
        root.paths(&["query", "structs", "src"])?,
        Vec::<String>::new()
    );
    assert_eq!(
        root.paths(&[
            "query",
            "functions",
            "--language",
            "rust",
            "src/b.py",
            "src"
        ])?,
        [native("src/a.rs")]
    );
    for (path, source, node) in [
        (
            "test.c",
            "struct Thing { int n; };",
            "(struct_specifier) @item",
        ),
        (
            "test.h",
            "struct Thing { int n; };",
            "(struct_specifier) @item",
        ),
        ("test.cs", "struct Thing {}", "(struct_declaration) @item"),
        (
            "test.go",
            "package p\ntype Thing struct{}",
            "(struct_type) @item",
        ),
    ] {
        root.write(path, source)?;
        assert_eq!(root.paths(&["query", "--query", node, path])?, [path]);
    }
    Ok(())
}

#[test]
fn walks_in_path_order_and_uses_only_gitignore_rules() -> TestResult<()> {
    let root = Sandbox::new()?;
    root.write("tree/.gitignore", "ignored.rs\n")?;
    root.write("tree/.ignore", "a.rs\n")?;
    root.write("tree/.git/info/exclude", "b.rs\n")?;
    for path in [
        "a.rs",
        "b.rs",
        "nested/c.rs",
        "nested.rs",
        "ignored.rs",
        ".hidden.rs",
        "other.txt",
    ] {
        root.write(&format!("tree/{path}"), "struct Example;")?;
    }
    assert_eq!(
        root.paths(&["query", "structs", "tree/ignored.rs", "tree"])?,
        [
            "tree/ignored.rs".to_owned(),
            native("tree/a.rs"),
            native("tree/b.rs"),
            native("tree/nested/c.rs"),
            native("tree/nested.rs")
        ]
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn follows_only_explicit_symlinks() -> TestResult<()> {
    use std::os::unix::fs::symlink;

    let root = Sandbox::new()?;
    root.write("actual.rs", "struct Example;")?;
    root.write("tree/plain.rs", "struct Plain;")?;
    symlink("../actual.rs", root.0.join("tree/alias.rs")).unwrap();
    assert_eq!(
        root.paths(&["query", "structs", "tree", "tree/alias.rs"])?,
        ["tree/plain.rs", "tree/alias.rs"]
    );
    Ok(())
}

#[test]
fn reports_typed_failures_and_lists_query_metadata() -> TestResult<()> {
    let root = Sandbox::new()?;
    root.write("input.rs", "struct Example;")?;
    root.write("input.py", "class A: pass")?;
    root.write("bad.rs", [0xff])?;
    fs::create_dir(root.0.join("empty")).unwrap();
    for (arguments, id) in [
        (&["query"][..], "usage"),
        (&["query", "structs"], "usage"),
        (&["query", "structs", "file.txt"], "usage"),
        (&["query", "structs", "empty"], "usage"),
        (
            &["query", "--query", "x", "--query-file", "q", "input.rs"],
            "usage",
        ),
        (&["query", "--query", "x", "input.rs", "input.py"], "usage"),
        (&["query", "absent", "input.rs"], "unknown_query"),
        (
            &["query", "structs", "--language", "absent", "input.rs"],
            "unknown_language",
        ),
        (&["query", "--query", "(", "input.rs"], "query_compile"),
        (
            &["query", "--query", "(struct_item)", "input.rs"],
            "capture",
        ),
        (&["query", "structs", "bad.rs"], "file_read"),
        (&["query", "structs", "absent.rs"], "file_read"),
        (
            &["query", "--query-file", "absent.scm", "input.rs"],
            "file_read",
        ),
    ] {
        let result = root.run(arguments, 1)?;
        assert_eq!(result["error"]["id"], format!("treesitter.{id}"));
    }
    let queries = root.run(&["queries"], 0)?;
    let languages = queries["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["language"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(languages, ["c", "csharp", "python", "rust"].into());
    assert_eq!(
        root.run(&["queries", "--language", "go"], 0)?["value"],
        json!([])
    );
    for (args, terms) in [
        (
            &["--help"][..],
            &["languages", "queries", "query", "Example:"][..],
        ),
        (
            &["query", "--help"],
            &["<NAME>", "<PATH>", "--query", "--query-file", "--language"],
        ),
    ] {
        let output = root.command().args(args).output().unwrap();
        assert!(output.status.success());
        let help = String::from_utf8(output.stdout).unwrap();
        for term in terms {
            assert!(help.contains(term), "{help}");
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn reports_non_utf8_path() -> TestResult<()> {
    use std::os::unix::ffi::OsStrExt;

    let root = Sandbox::new()?;
    let name = std::ffi::OsStr::from_bytes(b"invalid-\xff.rs");
    fs::write(root.0.join(name), "struct Example;").unwrap();
    let output = root
        .command()
        .args(["query", "structs"])
        .arg(name)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["error"]["id"], "treesitter.file_read");
    Ok(())
}
