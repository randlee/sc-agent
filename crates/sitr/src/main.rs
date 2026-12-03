use clap::Parser;
use cli::{Cli, Command};
use serde_json::{Value, json};
use sitr::parser_error;
use std::io::Write;
mod cli;
fn main() {
    let parsed = Cli::try_parse();
    if let Err(error) = &parsed
        && matches!(
            error.kind(),
            clap::error::ErrorKind::DisplayVersion | clap::error::ErrorKind::DisplayHelp
        )
    {
        if error.print().is_err() {
            std::process::exit(1);
        }
        return;
    }
    let environment = std::env::vars_os().collect::<Vec<_>>();
    let value = sc_agent_log::respond(
        "sitr",
        |name| sc_agent_log::log_root(name, &environment),
        |logger| {
            let cli = parsed.map_err(|e| sc_agent_types::error("treesitter.usage", e))?;
            let value = match cli.command {
                Command::Languages => sc_treesitter::languages(),
                Command::Queries { language } => {
                    sc_treesitter::queries(&language).map_err(parser_error)?
                }
                Command::Query {
                    language,
                    query,
                    file,
                } => {
                    let source = std::fs::read_to_string(&file).map_err(|e| {
                        sc_agent_types::error(
                            "treesitter.file_read",
                            format!("{}: {e}", file.display()),
                        )
                    })?;
                    sc_treesitter::predefined(&language, &query, &source).map_err(parser_error)?
                }
            };
            sc_agent_log::log(logger, "sitr.result", json!({"result":value}))?;
            Ok(value)
        },
    );
    let status = if value.get("ok") == Some(&Value::Bool(true)) {
        0
    } else {
        1
    };
    if writeln!(std::io::stdout().lock(), "{value}").is_err() {
        std::process::exit(1);
    }
    std::process::exit(status);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct TempLogRoot(PathBuf);

    impl TempLogRoot {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "sitr-flush-test-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed),
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Ok(Self(path)),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            }
        }
    }

    impl Drop for TempLogRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn parser_errors_keep_the_original_tagged_output() -> Result<(), Box<dyn std::error::Error>> {
        let language = sc_treesitter::language("python")?;
        let cases = [
            (
                sc_treesitter::queries("absent"),
                "treesitter.unknown_language",
                "unknown language \"absent\"; use sitr languages",
                "Choose a language listed by sitr languages.",
            ),
            (
                sc_treesitter::predefined("rust", "absent", "fn f(){}"),
                "treesitter.unknown_query",
                "unknown query \"absent\"; use sitr queries",
                "Choose a query listed by sitr queries for the language.",
            ),
            (
                sc_treesitter::query(&language, "x", "("),
                "treesitter.query_compile",
                "Query error at 1:2. Invalid syntax:\n(\n ^",
                "Correct the tree-sitter query for the selected language.",
            ),
        ];
        for (result, id, message, action) in cases {
            let failure = result.err().ok_or("invalid query accepted")?;
            assert_eq!(
                sc_agent_types::result(Err(parser_error(failure))),
                json!({"ok": false, "error": {"id": id, "message": message,
                    "category": "validation", "action": action}})
            );
        }
        Ok(())
    }
    #[test]
    fn closed_logger_flush_returns_the_original_failure() -> Result<(), Box<dyn std::error::Error>>
    {
        let root = TempLogRoot::new()?;
        let logger =
            sc_agent_log::default_logger(&sc_agent_types::Slug::new("sitr-flush-test")?, &root.0)?;
        logger.shutdown()?;
        let failed = sc_agent_types::after_failure(
            sc_agent_types::result(Ok(json!("success"))),
            logger.flush(),
            "log.flush",
        );
        let original =
            sc_agent_types::result(Err(sc_agent_types::error("treesitter.usage", "bad input")));
        let preserved = sc_agent_types::after_failure(original, logger.flush(), "log.flush");
        assert_eq!(preserved["error"]["id"], "treesitter.usage");
        let message = preserved["error"]["message"]
            .as_str()
            .ok_or("missing message")?;
        assert!(message.contains("bad input"));
        assert!(message.contains("log.flush"));
        let shutdown =
            sc_agent_types::after_failure(preserved, Err("shutdown failed"), "log.shutdown");
        assert_eq!(shutdown["error"]["id"], "treesitter.usage");
        assert!(
            shutdown["error"]["message"]
                .as_str()
                .is_some_and(|s| s.contains("shutdown failed"))
        );
        assert_eq!(failed["error"]["id"], "log.flush");
        assert_eq!(
            failed["error"]["message"],
            logger
                .flush()
                .err()
                .ok_or("closed logger flushed")?
                .to_string()
        );
        Ok(())
    }
}
