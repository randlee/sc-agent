use sc_treesitter::{language, matches, queries};
use std::collections::BTreeSet;

#[test]
fn each_builtin_produces_its_expected_captures() {
    let samples: &[(&str, &str, &str, &str, &[&str])] = &[
        ("c", "enums", "enum E { A };", "name", &["E"]),
        ("c", "structs", "struct S { int a; };", "name", &["S"]),
        (
            "c",
            "variants",
            "enum E { A = 1, /* comment */ B };",
            "name",
            &["A", "B"],
        ),
        (
            "c",
            "struct-fields",
            "struct S { int a; /* comment */ const float b; };",
            "name",
            &["a", "b"],
        ),
        (
            "c",
            "function-declarations",
            "int a(void); int *b(void); int **c(void); MYLIB_API int d(void); extern \"C\" { int e(void); } static inline int body(void) { return 0; } int (*pointer)(void);",
            "name",
            &["a", "b", "c", "d", "e"],
        ),
        ("csharp", "enums", "enum E { A }", "name", &["E"]),
        (
            "csharp",
            "classes",
            "/// Documented\n[Attr]\nclass Box<T> {}",
            "name",
            &["Box"],
        ),
        (
            "csharp",
            "interfaces",
            "/// Documented\n[Attr]\ninterface IBox<T> {}",
            "name",
            &["IBox"],
        ),
        (
            "csharp",
            "records",
            "/// Documented\n[Attr]\nrecord R; [Attr]\nrecord class RC; [Attr]\nrecord struct RS;",
            "name",
            &["R", "RC", "RS"],
        ),
        ("csharp", "structs", "struct S {}", "name", &["S"]),
        (
            "csharp",
            "variants",
            "enum E { [Attr] A = 1, /* comment */ B }",
            "name",
            &["A", "B"],
        ),
        (
            "csharp",
            "struct-fields",
            "record struct S(int A) { [Attr] int b = 2; /* comment */ int c; }",
            "name",
            &["A", "b", "c"],
        ),
        (
            "python",
            "branches",
            "match value:\n    case 1:\n        pass",
            "arm",
            &["1"],
        ),
        (
            "python",
            "classes",
            "@decorator\nclass S: pass",
            "name",
            &["S"],
        ),
        (
            "python",
            "class-fields",
            "@decorator\nclass S:\n    a: int = 1 # comment\n    b: str",
            "name",
            &["a", "b"],
        ),
        ("python", "functions", "def f(): pass", "name", &["f"]),
        (
            "rust",
            "attributes",
            "#[derive(Clone)]\nstruct S;",
            "owner",
            &["S"],
        ),
        ("rust", "enums", "enum E { A }", "name", &["E"]),
        ("rust", "functions", "fn f() {}", "name", &["f"]),
        ("rust", "impls", "impl S {}", "type", &["S"]),
        (
            "rust",
            "match-arms",
            "fn f() { match n { 0 => (), _ => () } }",
            "arm",
            &["0", "_"],
        ),
        (
            "rust",
            "struct-fields",
            "struct S { #[attr] a: i32, /* comment */ b: bool }",
            "name",
            &["a", "b"],
        ),
        ("rust", "structs", "struct S;", "name", &["S"]),
        (
            "rust",
            "variants",
            "enum E { #[attr] A = 1, /* comment */ B(i32), C }",
            "name",
            &["A", "B", "C"],
        ),
    ];
    let inventory = queries(None).unwrap();
    let inventory = inventory.as_array().unwrap();
    assert_eq!(inventory.len(), samples.len());
    let mut checked = BTreeSet::new();
    for &(lang, name, source, capture, expected) in samples {
        assert!(checked.insert((lang, name)));
        let row = inventory
            .iter()
            .find(|row| row["language"] == lang && row["name"] == name)
            .unwrap();
        assert!(!row["description"].as_str().unwrap().is_empty());
        let grammar = language(lang).unwrap();
        let found = matches(&grammar, source, row["query"].as_str().unwrap()).unwrap();
        let names = found
            .iter()
            .flat_map(|entry| entry.captures.iter())
            .filter(|(label, _)| label == capture)
            .map(|(_, span)| span.text.join("\n"))
            .collect::<Vec<_>>();
        assert_eq!(names, expected, "{lang}/{name}");
        assert_eq!(found.len(), expected.len(), "{lang}/{name}");
    }
}

#[test]
fn definition_queries_preserve_decorations_and_neighbours() -> Result<(), sc_treesitter::Error> {
    for (lang, name, prefix, decorated, neighbour) in [
        (
            "rust",
            "structs",
            "",
            "/// Documented\n#[attr]\nstruct S;",
            "struct T;",
        ),
        (
            "rust",
            "enums",
            "",
            "/// Documented\n#[attr]\nenum E { A }",
            "enum F { B }",
        ),
        (
            "rust",
            "functions",
            "",
            "/// Documented\n#[attr]\nfn f() {}",
            "fn g() {}",
        ),
        (
            "csharp",
            "structs",
            "namespace Example;\n",
            "/// Documented\n[Attr]\nstruct S {}",
            "struct T {}",
        ),
        (
            "csharp",
            "enums",
            "namespace Example;\n",
            "/// Documented\n[Attr]\nenum E { A }",
            "enum F { B }",
        ),
        (
            "csharp",
            "classes",
            "namespace Example;\n",
            "/// Documented\n[Attr]\nclass Box<T> {}",
            "class Other {}",
        ),
        (
            "csharp",
            "interfaces",
            "namespace Example;\n",
            "/// Documented\n[Attr]\ninterface IBox<T> {}",
            "interface IOther {}",
        ),
        (
            "csharp",
            "records",
            "namespace Example;\n",
            "/// Documented\n[Attr]\nrecord R;",
            "record Other;",
        ),
        (
            "c",
            "function-declarations",
            "",
            "// Documented\n\nint *f(void);",
            "int g(void);",
        ),
        (
            "python",
            "classes",
            "",
            "@decorate\nclass S:\n    pass",
            "class T: pass",
        ),
        (
            "python",
            "functions",
            "",
            "@decorate\ndef f():\n    pass",
            "def g(): pass",
        ),
        (
            "rust",
            "structs",
            "const A: i32 = 0; ",
            "// header\n\n/// Documented\nstruct S;",
            "struct T;",
        ),
    ] {
        let source = format!("{prefix}{decorated}\n{neighbour}\n");
        let found = builtin_text(lang, name, &source)?;
        assert_eq!(found, [decorated, neighbour], "{lang}/{name}");
    }
    Ok(())
}

#[test]
fn csharp_classes_exclude_records_and_c_function_declarations_keep_their_limits()
-> Result<(), sc_treesitter::Error> {
    let source = "class C<T> {} record R; record class RC; record struct RS;";
    assert_eq!(
        builtin_text("csharp", "classes", source)?,
        ["class C<T> {}"]
    );
    assert_eq!(builtin_text("csharp", "records", source)?.len(), 3);

    let source = "class Outer { class Inner {} } partial class P {} partial class P {}";
    assert_eq!(
        builtin_text("csharp", "classes", source)?,
        [
            "class Outer { class Inner {} }",
            "class Inner {}",
            "partial class P {}",
            "partial class P {}",
        ]
    );
    let source = "partial interface I {} partial interface I {}";
    assert_eq!(
        builtin_text("csharp", "interfaces", source)?,
        ["partial interface I {}", "partial interface I {}"]
    );
    assert_eq!(
        builtin_text("csharp", "structs", "record struct RS;")?,
        ["record struct RS;"]
    );

    let source = "int a(void), b(void); int *c(void); int **d(void); int ***three(void); int *(*function_pointer_return(void))(void); MYLIB_API int e(void); MYLIB_API struct foo *h(void); extern \"C\" { int f(void); } static inline int body(void) { return 0; } int (*pointer)(void);";
    assert_eq!(
        builtin_text("c", "function-declarations", source)?,
        [
            "int a(void), b(void);",
            "int a(void), b(void);",
            "int *c(void);",
            "int **d(void);",
            "MYLIB_API int e(void);",
            "foo *h(void);",
            "int f(void);",
        ]
    );
    Ok(())
}

#[test]
fn builtin_limits_keep_unsupported_c_and_rust_members_out() -> Result<(), sc_treesitter::Error> {
    let source = "enum { A, B }; union U { int a; }; struct S { struct { int hidden; } nested; int visible; };";
    for name in ["enums", "variants"] {
        assert!(builtin_text("c", name, source)?.is_empty());
    }
    assert_eq!(
        builtin_text("c", "struct-fields", source)?,
        ["struct { int hidden; } nested;", "int visible;"]
    );
    assert_eq!(builtin_text("c", "structs", source)?.len(), 1);
    let source = "enum E { A { hidden: i32 } } struct S { visible: i32 }";
    assert_eq!(
        builtin_text("rust", "struct-fields", source)?,
        ["visible: i32"]
    );
    Ok(())
}

fn builtin_text(lang: &str, name: &str, source: &str) -> Result<Vec<String>, sc_treesitter::Error> {
    let grammar = language(lang)?;
    let query = sc_treesitter::predefined_text(lang, name)?;
    Ok(matches(&grammar, source, query)?
        .into_iter()
        .map(|entry| entry.span.text.join("\n"))
        .collect())
}

#[test]
fn spans_use_inclusive_byte_columns_and_exclude_line_endings() {
    let grammar = language("rust").unwrap();
    for (source, query, lines, columns, text) in [
        (
            "\n  struct S {\n x: i32\n}",
            "(struct_item) @node",
            [2, 4],
            [3, 1],
            &["struct S {", " x: i32", "}"][..],
        ),
        (
            "/// Docs\nstruct S;",
            "(line_comment) @node",
            [1, 1],
            [1, 8],
            &["/// Docs"],
        ),
        (
            "struct S {\r\n x: i32\r\n}\r\n",
            "(struct_item) @node",
            [1, 3],
            [1, 1],
            &["struct S {", " x: i32", "}"],
        ),
        (
            "fn f() { let x = 1 }",
            "(MISSING \";\") @node",
            [1, 1],
            [19, 18],
            &[""],
        ),
    ] {
        let found = matches(&grammar, source, query).unwrap();
        assert_eq!(found.len(), 1, "{source}");
        let span = &found[0].captures[0].1;
        assert_eq!(span.lines, lines, "{source}");
        assert_eq!(span.columns, columns, "{source}");
        assert_eq!(span.text, text, "{source}");
    }
}

#[test]
fn additional_grammars_parse_source() {
    for (lang, source, pattern) in [
        (
            "c",
            "struct Thing { int a; };",
            "(struct_specifier name: (_) @name)",
        ),
        (
            "csharp",
            "struct Thing {}",
            "(struct_declaration name: (_) @name)",
        ),
        ("go", "package Thing", "(package_identifier) @name"),
    ] {
        let grammar = language(lang).unwrap();
        let found = matches(&grammar, source, pattern).unwrap();
        assert_eq!(found.len(), 1, "{lang}");
        assert_eq!(found[0].captures[0].1.text, ["Thing"], "{lang}");
    }
}
