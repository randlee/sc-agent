"""Gate rule: a crate does not re-export another crate's items (`pub use <other_crate>::...`)."""

import re

PUB_USE = re.compile(r"\bpub(?:\([^)]*\))?\s+use\s+(?:::)?\s*([A-Za-z_]\w*)")


def reexports(masked_text, crates):
    """Yield (line, crate) for each `pub use` whose path starts at another crate. `masked_text` has comments and
    strings blanked; `crates` are the snake_case names of every crate this workspace depends on or contains."""
    for line_number, line in enumerate(masked_text.splitlines(), 1):
        for match in PUB_USE.finditer(line):
            if match.group(1) in crates:
                yield line_number, match.group(1)
