#[cfg(feature = "python")]
pub mod python;

/// Convert a syntax query failure into the shared result error.
#[must_use]
pub fn parser_error(failure: sc_treesitter::Error) -> sc_agent_types::Error {
    sc_agent_types::error(failure.id, failure.message)
}
