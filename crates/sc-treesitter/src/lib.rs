use constants::{LANGUAGES, PREDEFINED};
use serde_json::{Value, json};
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator};
mod constants;

/// An error produced by the standalone parser.
#[derive(Debug)]
pub struct Error {
    pub id: &'static str,
    pub message: String,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}
fn error(id: &'static str, message: impl std::fmt::Display) -> Error {
    Error {
        id,
        message: message.to_string(),
    }
}

pub fn languages() -> Value {
    json!(LANGUAGES.iter().map(|entry| entry.0).collect::<Vec<_>>())
}
/// Language for a file extension.
pub fn language_of(extension: &str) -> Option<&'static str> {
    LANGUAGES
        .iter()
        .find(|entry| entry.1.contains(&extension))
        .map(|entry| entry.0)
}
pub fn language(name: &str) -> Result<Language, Error> {
    LANGUAGES
        .iter()
        .find(|entry| entry.0 == name)
        .map(|entry| entry.2.into())
        .ok_or_else(|| {
            error(
                "treesitter.unknown_language",
                format!("unknown language {name:?}; use sitr languages"),
            )
        })
}
/// Built-in queries, for one language or all of them.
pub fn queries(name: Option<&str>) -> Result<Value, Error> {
    name.map(language).transpose()?;
    Ok(json!(
        PREDEFINED
            .iter()
            .filter(|entry| name.is_none_or(|name| name == entry.0))
            .map(|(language, name, description, query)| json!({
                "language": language, "name": name, "description": description, "query": query
            }))
            .collect::<Vec<_>>()
    ))
}
fn run<T>(
    language: &Language,
    source: &str,
    query: &str,
    mut each: impl FnMut(&[(&str, Node<'_>)]) -> Result<T, Error>,
) -> Result<Vec<T>, Error> {
    let query = Query::new(language, query).map_err(|e| error("treesitter.query_compile", e))?;
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .map_err(|e| error("treesitter.parse", e))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| error("treesitter.parse", "tree-sitter parse failed"))?;
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&query, tree.root_node(), source.as_bytes());
    let mut found = Vec::new();
    while let Some(matched) = matches.next() {
        let captures = matched
            .captures()
            .iter()
            .map(|capture| {
                let name = query
                    .capture_names()
                    .get(capture.index as usize)
                    .ok_or_else(|| error("treesitter.capture", "capture name absent"))?;
                Ok((*name, capture.node))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        found.push(each(&captures)?);
    }
    Ok(found)
}
/// Every capture of every match, in one list.
pub fn query(language: &Language, source: &str, query: &str) -> Result<Value, Error> {
    let found = run(language, source, query, |captures| {
        captures
            .iter()
            .map(|(name, node)| {
                Ok(json!({"name":name,"text":node.utf8_text(source.as_bytes()).map_err(|e|error("treesitter.capture",e))?,"start_byte":node.start_byte(),"end_byte":node.end_byte(),"start_line":node.start_position().row+1,"end_line":node.end_position().row+1}))
            })
            .collect::<Result<Vec<_>, Error>>()
    })?;
    Ok(json!(found.concat()))
}
/// Matched code: 1-based inclusive lines and columns, and one string per line.
pub struct Span {
    pub lines: [usize; 2],
    pub columns: [usize; 2],
    pub text: Vec<String>,
}
fn span(source: &str, first: Node<'_>, last: Node<'_>) -> Result<Span, Error> {
    let text = source
        .get(first.start_byte()..last.end_byte())
        .ok_or_else(|| error("treesitter.capture", "capture is outside the source"))?
        .trim_end_matches(['\r', '\n']);
    let start = first.start_position();
    let end = text
        .rfind('\n')
        .map_or(start.column + text.len(), |at| text.len() - at - 1);
    Ok(Span {
        lines: [start.row + 1, start.row + 1 + text.matches('\n').count()],
        columns: [start.column + 1, end],
        text: format!("{text}\n").lines().map(str::to_owned).collect(),
    })
}
/// One match: its whole span and each named capture.
pub struct Match {
    pub span: Span,
    pub captures: Vec<(String, Span)>,
}
/// Every match; `@item` marks the span.
pub fn matches(language: &Language, source: &str, query: &str) -> Result<Vec<Match>, Error> {
    run(language, source, query, |captures| {
        let marked = captures.iter().any(|(name, _)| *name == "item");
        let nodes = || {
            captures
                .iter()
                .filter(|(name, _)| !marked || *name == "item")
                .map(|(_, node)| *node)
        };
        let first = nodes().min_by_key(Node::start_byte);
        let last = nodes().max_by_key(Node::end_byte);
        let (Some(first), Some(last)) = (first, last) else {
            return Err(error(
                "treesitter.capture",
                "a match has no captures; mark the wanted node with @item",
            ));
        };
        Ok(Match {
            span: span(source, first, last)?,
            captures: captures
                .iter()
                .filter(|(name, _)| *name != "item")
                .map(|(name, node)| Ok(((*name).to_owned(), span(source, *node, *node)?)))
                .collect::<Result<_, Error>>()?,
        })
    })
}
/// Text of a built-in query.
pub fn predefined_text(language_name: &str, name: &str) -> Result<&'static str, Error> {
    PREDEFINED
        .iter()
        .find(|(language, query, ..)| *language == language_name && *query == name)
        .map(|entry| entry.3)
        .ok_or_else(|| {
            error(
                "treesitter.unknown_query",
                format!("unknown query {name:?}; use sitr queries"),
            )
        })
}
pub fn predefined(language_name: &str, name: &str, source: &str) -> Result<Value, Error> {
    let text = predefined_text(language_name, name)?;
    query(&language(language_name)?, source, text)
}
