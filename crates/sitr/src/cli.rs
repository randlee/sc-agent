use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;
/// Find code by syntax with tree-sitter queries; prints JSON.
#[derive(Parser)]
#[command(name = "sitr", version)]
#[command(after_help = "Example: sitr query structs src/")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}
#[derive(Subcommand)]
pub enum Command {
    /// List the supported languages.
    Languages,
    /// List the built-in queries with their descriptions and text.
    Queries {
        /// Only this language.
        #[arg(long)]
        language: Option<String>,
    },
    /// Run a query over files and directories.
    #[command(
        override_usage = "sitr query <NAME> <PATH>...\n       sitr query --query <TEXT> <PATH>...\n       sitr query --query-file <FILE> <PATH>..."
    )]
    Query(Query),
}
#[derive(Args)]
pub struct Query {
    /// Tree-sitter query text.
    #[arg(long, conflicts_with = "query_file")]
    pub query: Option<String>,
    /// File holding the query text.
    #[arg(long)]
    pub query_file: Option<PathBuf>,
    /// Read only files of this language, by extension.
    #[arg(long)]
    pub language: Option<String>,
    /// Built-in query name, unless a query is given; then files or directories.
    #[arg(required = true)]
    pub arguments: Vec<PathBuf>,
}
