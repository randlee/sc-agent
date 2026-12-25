# Requirement: CLI structural search

**Status:** Approved  
**Version:** 0.1.1  
**Created:** 2026-12-23  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0304: CLI structural search

**Status:** Approved  

### Requirement Statement

Definitions: CLI means command-line interface. A loaded grammar is a tree-sitter grammar loaded by `sc-treesitter`. A capture is a name that a tree-sitter query gives to a piece of source code. A match is one place in a source file that a query selects. A line range is the first and last line numbers of a match.

**MUST statements:**

- The `sitr query` command MUST accept any tree-sitter query whose matches have a capture, for any loaded grammar.
- For each match, `sitr query` MUST print the path of the file.
- For each match, `sitr query` MUST print the line range.
- For each match, `sitr query` MUST print the matched text.

### Rationale

An agent that searches code by structure needs to know where each match is and what it says, without writing Python or opening whole files (issues #738 and #739). Tree-sitter gives no position for a match without a capture, so there is nothing to print for it.

Owner ruling (2026-12-23), Rand Lee: "I would expect that a query would return a struct[]/tuple[] w/ file path (either absolute or relative to base), line # span [start,end] or [start,length], and string[] of text/content."

Owner approval (2026-12-24), Rand Lee: "ok, finalize the plan".

Owner approval (2026-12-25), Rand Lee, of splitting the second statement into three: "yes those are approved".

Owner approval (2026-12-25), Rand Lee, relayed by ai-lead, of the "line range" wording and its definition: "yes".

### Success Criteria

**Acceptance Criteria:**

- [ ] A test runs a query that is not predefined through `sitr query` and gets its matches.
- [ ] A test compares the printed path, line numbers and text of one match with the known position and content in a fixture file.

### Dependencies

**Related:**

- REQ-SAG-0301
- REQ-SAG-0303