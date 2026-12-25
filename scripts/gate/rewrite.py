#!/usr/bin/env python3
"""Build and verify the shipped workspace and installed wheel."""

import ast
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

from reexports import reexports

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT
MANIFEST = SOURCE / "Cargo.toml"
WHEEL = SOURCE / "crates/sc-agent-py"
# The wheel owns decidr's bindings; sitr also builds a standalone wheel.
BINDINGS = [WHEEL, SOURCE / "crates/sitr/src/python.rs", SOURCE / "crates/sc-agent/src"]
ALLOWED = set(
    "ureq serde serde_json crossbeam-channel keyring dotenvy ulid sc-sha sc-config ctrlc sc-observability clap pyo3 thiserror tree-sitter tree-sitter-python tree-sitter-rust rusqlite ignore tree-sitter-c tree-sitter-c-sharp tree-sitter-go tree-sitter-language".split()
)
PACKAGES = {
    "sc-agent",
    "sc-agent-py",
    "decidr",
    "sc-agent-root",
    "sc-treesitter",
    "sitr",
    "sc-agent-schema",
    "sc-agent-sqlite",
    "sc-agent-types",
    "sc-agent-config",
    "sc-agent-http",
    "sc-agent-log",
    "sc-decision-systemone",
    "sc-anthropic",
    "sc-openai",
    "sc-decision-runner",
    "sc-llm",
}
COMMAND_TIMEOUT_SECONDS = 900
failed = []


def check(name, failures):
    problems = list(failures)
    print(f"{'FAIL' if problems else 'PASS'} {name}", flush=True)
    for problem in problems:
        print(f"  {problem}", flush=True)
    if problems:
        failed.append(name)


def run(name, command):
    print("+ " + " ".join(command), flush=True)
    try:
        result = subprocess.run(
            command, cwd=ROOT, check=False, timeout=COMMAND_TIMEOUT_SECONDS
        )
    except subprocess.TimeoutExpired:
        check(name, [f"timed out after {COMMAND_TIMEOUT_SECONDS} seconds"])
        return False
    check(name, [] if result.returncode == 0 else [f"exit {result.returncode}"])
    return result.returncode == 0


def mask_rust(text):
    """Blank Rust comments and string/char literals, keeping newlines so line numbers hold."""
    masked = list(text)
    tokens = re.compile(
        r"""//[^\n]*|/\*|(?:b|c)?r(?P<hash>\#{0,255})".*?"(?P=hash)|"(?:\\.|[^"\\])*"|b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F][0-9a-fA-F_]*\}|.)|[^'\\\n])' """,
        re.S | re.X,
    )
    offset = 0
    while match := tokens.search(text, offset):
        start, end = match.span()
        if match.group() == "/*":
            depth = 1
            for marker in re.finditer(r"/\*|\*/", text[end:]):
                depth += 1 if marker.group() == "/*" else -1
                if depth == 0:
                    end += marker.end()
                    break
            else:
                end = len(text)
        masked[start:end] = ["\n" if char == "\n" else " " for char in text[start:end]]
        offset = end
    return "".join(masked)


def raises_wheel_error(path):
    """Public operations return errors; module attribute lookup follows Python's protocol."""
    tree = ast.parse(path.read_text(), filename=str(path))
    attribute_errors = {
        node
        for function in tree.body
        if path == WHEEL / "python/sc_agent/__init__.py"
        and isinstance(function, ast.FunctionDef)
        and function.name == "__getattr__"
        for node in function.body
        if isinstance(node, ast.Raise)
        and isinstance(node.exc, ast.Call)
        and isinstance(node.exc.func, ast.Name)
        and node.exc.func.id == "AttributeError"
    }
    return any(
        isinstance(node, ast.Raise) and node not in attribute_errors
        for node in ast.walk(tree)
    )


rust = sorted(
    p
    for p in SOURCE.rglob("*.rs")
    if not set(p.relative_to(SOURCE).parts) & {"target", ".git"}
)
check("Rust sources", [] if rust else ["replacement Rust source does not exist"])
# Crate budgets are a merge gate (Rand 00:31 / 02:18 2 Dec): over limit or unlimited fails.
try:
    size_report = subprocess.run(
        [sys.executable, str(ROOT / "scripts/gate/crate_size_report.py")],
        cwd=ROOT,
        check=False,
        timeout=COMMAND_TIMEOUT_SECONDS,
    )
    size_errors = (
        ["crate size report failed (see FAIL rows above)"]
        if size_report.returncode
        else []
    )
except subprocess.TimeoutExpired:
    size_errors = ["crate size report timed out"]
check("crate size limits", size_errors)
check(
    "no re-exports of another crate",
    (
        f"{p.relative_to(ROOT)}:{i}: pub use {name}"
        for p in rust
        for i, name in reexports(
            mask_rust(p.read_text()),
            {n.replace("-", "_") for n in ALLOWED | PACKAGES}
            | {"std", "core", "alloc"},
        )
    ),
)
check(
    "data-only constants",
    (
        f"{p.relative_to(ROOT)}:{i}: {match.group()}"
        for p in sorted(SOURCE.glob("crates/*/src/**/constants.rs"))
        for i, line in enumerate(mask_rust(p.read_text()).splitlines(), 1)
        for match in re.finditer(r"\b(?:fn|impl|mod|macro)\b|\b[A-Za-z_]\w*!", line)
    ),
)
# The only permitted builder use is in the default_logger function.
check(
    "logger builder",
    (
        str(p.relative_to(ROOT))
        for p in rust
        if "LoggerBuilder"
        in re.sub(r"(?ms)^pub fn default_logger\b.*?^}", "", p.read_text())
    ),
)
check(
    "Python dependency",
    (
        str(p.relative_to(ROOT))
        for p in SOURCE.rglob("pyproject.toml")
        if any(
            re.match(r"sc[-_]observability\b", dep)
            for dep in tomllib.loads(p.read_text())
            .get("project", {})
            .get("dependencies", [])
        )
    ),
)
python = [
    p
    for p in (WHEEL / "python").rglob("*.py")
    if "tests" not in p.parts and "target" not in p.parts
]
templates = list(SOURCE.rglob("consumer.py.j2"))
check(
    "returned errors",
    (
        str(p.relative_to(ROOT))
        for p in python + templates
        if (
            raises_wheel_error(p)
            if p.suffix == ".py"
            else re.search(r"(?m)^\s*raise\b", p.read_text())
        )
    ),
)
check(
    "wheel signatures",
    (
        str(p.relative_to(ROOT))
        for p in rust
        if any(p == b or p.is_relative_to(b) for b in BINDINGS)
        and re.search(
            r"(?s)#\[pyfunction[^]]*\]\s*fn\s+\w+[^{}]*->\s*(?:PyResult|Result\s*<[^;{}]*PyErr)",
            p.read_text(),
        )
    ),
)
cli_ready = False
if MANIFEST.exists():
    try:
        metadata = subprocess.run(
            [
                "cargo",
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--manifest-path",
                str(MANIFEST),
            ],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            check=False,
            timeout=COMMAND_TIMEOUT_SECONDS,
        )
    except subprocess.TimeoutExpired:
        check(
            "dependencies",
            [f"cargo metadata timed out after {COMMAND_TIMEOUT_SECONDS} seconds"],
        )
    else:
        if metadata.returncode:
            check("dependencies", [f"cargo metadata exit {metadata.returncode}"])
        else:
            packages = json.loads(metadata.stdout)["packages"]
            local = {p["name"] for p in packages}
            check("workspace members", sorted(local - PACKAGES))
            check(
                "dependencies",
                (
                    f"{p['name']}: {d['name']}"
                    for p in packages
                    for d in p["dependencies"]
                    if d["name"] not in ALLOWED | local
                    and not (
                        p["name"] in {"decidr", "sitr"}
                        and d["name"] == "sc-docli"
                        and d["kind"] == "dev"
                    )
                ),
            )
            check(
                "rusqlite dependency",
                (
                    f"{p['name']}: rusqlite must be =0.43.0 with bundled enabled"
                    for p in packages
                    for d in p["dependencies"]
                    if d["name"] == "rusqlite"
                    and (d["req"] != "=0.43.0" or "bundled" not in d["features"])
                ),
            )
    run(
        "format", ["cargo", "fmt", "--check", "--all", "--manifest-path", str(MANIFEST)]
    )
    run(
        "clippy",
        [
            "cargo",
            "clippy",
            "--locked",
            "--workspace",
            "--all-features",
            "--manifest-path",
            str(MANIFEST),
            "--",
            "-D",
            "warnings",
            "-D",
            "clippy::unwrap_used",
            "-D",
            "clippy::expect_used",
            "-D",
            "clippy::panic",
            "-D",
            "clippy::indexing_slicing",
        ],
    )
    run(
        "Rust contracts",
        [
            "cargo",
            "test",
            "--locked",
            "--workspace",
            "--all-features",
            "--manifest-path",
            str(MANIFEST),
        ],
    )
    cli_ready = run(
        "CLI build",
        [
            "cargo",
            "build",
            "--locked",
            "--workspace",
            "--bins",
            "--manifest-path",
            str(MANIFEST),
        ],
    )
else:
    check("workspace", [f"missing {MANIFEST.relative_to(ROOT)}"])
with tempfile.TemporaryDirectory(prefix="sc-agent-rewrite-") as temporary:
    wheel_manifest = WHEEL / "Cargo.toml"
    installed = False
    if run(
        "wheel build",
        [
            "maturin",
            "build",
            "--locked",
            "--manifest-path",
            str(wheel_manifest),
            "--out",
            temporary,
        ],
    ):
        wheels = list(Path(temporary).glob("*.whl"))
        if len(wheels) == 1:
            installed = run(
                "wheel install",
                [
                    sys.executable,
                    "-m",
                    "pip",
                    "install",
                    "--no-deps",
                    "--force-reinstall",
                    str(wheels[0]),
                ],
            )
        else:
            check("wheel install", [f"expected one wheel, found {len(wheels)}"])
    run(
        "gate script tests",
        [sys.executable, "-m", "unittest", "discover", "-s", "tests/gate", "-v"],
    )
    if installed and cli_ready:
        run(
            "wheel and CLI contracts",
            [
                sys.executable,
                "-m",
                "unittest",
                "discover",
                "-s",
                "tests/contract",
                "-v",
            ],
        )
        run(
            "rendered wheel loopback contracts",
            [sys.executable, str(WHEEL / "tests/loopback.py")],
        )
    else:
        check(
            "wheel and CLI contracts",
            ["not run: current binaries and wheel must build first"],
        )
        check(
            "rendered wheel loopback contracts",
            ["not run: current wheel must build first"],
        )
print(
    "FAILED: " + ", ".join(failed) if failed else "All rewrite gates passed", flush=True
)
sys.exit(bool(failed))
