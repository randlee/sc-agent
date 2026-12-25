# sitr

`sitr` provides tree-sitter syntax queries for C, C#, Go, Python and Rust.

The standalone `sitr` Python wheel uses this crate’s binding and ships type stubs and a `py.typed` marker. The same operations are available as `sc_agent.sitr` in the sc-agent wheel.

See the [sitr user guide](https://github.com/randlee/sc-agent/tree/main/crates/sc-agent-py/python/sc_agent/docs) for the relationship between syntax queries and decision workflows.

## Search from the command line

```sh
sitr languages
sitr queries
sitr queries --language rust
sitr query structs src/
sitr query --query '(struct_item) @item' input.rs
sitr query --query-file search.scm --language rust src/
```

The command infers languages from extensions. Directory searches skip hidden files,
symbolic links and paths excluded by `.gitignore`. Use `--language` to filter
mixed-language paths when supplying a custom query. Each JSON match includes the
path, inclusive line range, text split into lines and named captures. Paths
found in a directory use the platform's path separator. Explicit file paths
are returned as given. Use `@item` to set the match span.

## Write queries that survive code changes

Match stable names and syntax node types. Point the query at the crate directory
so it follows definitions moved between files. When looking up one definition,
check that the result contains exactly one match. Allow generic parameters by
matching the name field independently of the type parameters and body.
