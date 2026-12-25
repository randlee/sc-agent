from __future__ import annotations

import os
import stat
import subprocess
from pathlib import Path

import pytest
from test_fail_closed_probes import extract_run_block

WORKFLOW = Path(__file__).resolve().parents[3] / ".github" / "workflows" / "pypi-publish.yml"
TEST_COMMAND_TIMEOUT_SECONDS = 30

# anchor -> (uploader executable the step calls, extra argv before the files)
STEPS = {
    "name: Publish manifest-declared wheels and sdists to PyPI\n": "maturin",
    "name: Publish manifest-declared wheels and sdists to PyPI with twine\n": "twine",
}


def make_dist(root: Path, names: list[str]) -> Path:
    dist = root / "dist"
    dist.mkdir()
    for name in names:
        (dist / name).write_bytes(b"")
    return dist


def run_step(
    tmp_path: Path, anchor: str, tool: str, names: list[str], reject: str | None
) -> tuple[subprocess.CompletedProcess[str], list[str]]:
    """Run the workflow's real upload step against a fake uploader.

    The fake records one line per invocation and exits 1 when any file argument
    contains `reject`, standing in for PyPI answering 403 for one project.
    """
    make_dist(tmp_path, names)
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    log = tmp_path / "calls.log"
    fake = bin_dir / ("maturin" if tool == "maturin" else "python")
    body = (
        '#!/usr/bin/env bash\n'
        'echo "$*" >> "$UPLOAD_LOG"\n'
        'if [ -n "${REJECT:-}" ] && [[ "$*" == *"$REJECT"* ]]; then exit 1; fi\n'
    )
    fake.write_text(body, encoding="utf-8")
    fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
    script = extract_run_block(WORKFLOW.read_text(encoding="utf-8"), anchor)
    env = {
        **os.environ,
        "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
        "PYPI_REPOSITORY": "pypi",
        "UPLOAD_LOG": str(log),
        "REJECT": reject or "",
    }
    result = subprocess.run(
        ["bash", "-c", script],
        cwd=tmp_path,
        env=env,
        capture_output=True,
        text=True,
        timeout=TEST_COMMAND_TIMEOUT_SECONDS,
    )
    calls = log.read_text(encoding="utf-8").splitlines() if log.exists() else []
    return result, calls


DISTS = [
    "sc_decidr-0.5.3-cp311-abi3-manylinux_2_28_x86_64.whl",
    "sc_decidr-0.5.3.tar.gz",
    "sitr-0.5.3-cp311-abi3-manylinux_2_28_x86_64.whl",
    "sitr-0.5.3.tar.gz",
]


@pytest.mark.parametrize("anchor,tool", STEPS.items())
def test_rejected_package_does_not_block_the_others(
    tmp_path: Path, anchor: str, tool: str
) -> None:
    # sc_decidr sorts first and is rejected; sitr must still be uploaded.
    result, calls = run_step(tmp_path, anchor, tool, DISTS, reject="sc_decidr")

    assert result.returncode == 1, result.stdout + result.stderr
    assert len(calls) == 2
    assert any("sc_decidr-0.5.3" in call for call in calls)
    sitr_calls = [call for call in calls if "sitr-0.5.3" in call]
    assert len(sitr_calls) == 1
    assert "sitr-0.5.3.tar.gz" in sitr_calls[0]
    assert "sitr-0.5.3-cp311" in sitr_calls[0]
    assert "upload failed for: sc_decidr" in result.stderr


@pytest.mark.parametrize("anchor,tool", STEPS.items())
def test_each_package_is_uploaded_in_its_own_call(
    tmp_path: Path, anchor: str, tool: str
) -> None:
    result, calls = run_step(tmp_path, anchor, tool, DISTS, reject=None)

    assert result.returncode == 0, result.stdout + result.stderr
    assert len(calls) == 2
    for call in calls:
        assert ("sc_decidr-0.5.3" in call) != ("sitr-0.5.3" in call)
        assert "--skip-existing" in call


@pytest.mark.parametrize("anchor,tool", STEPS.items())
def test_package_names_are_matched_whole_not_by_prefix(
    tmp_path: Path, anchor: str, tool: str
) -> None:
    names = ["sitr-0.5.3.tar.gz", "sitr_extra-0.5.3.tar.gz"]
    result, calls = run_step(tmp_path, anchor, tool, names, reject=None)

    assert result.returncode == 0, result.stdout + result.stderr
    assert len(calls) == 2
    assert all(
        ("sitr-0.5.3" in call) != ("sitr_extra-0.5.3" in call) for call in calls
    )


@pytest.mark.parametrize("anchor,tool", STEPS.items())
def test_empty_dist_directory_fails(tmp_path: Path, anchor: str, tool: str) -> None:
    result, calls = run_step(tmp_path, anchor, tool, [], reject=None)

    assert result.returncode == 1
    assert calls == []
    assert "no Python distributions found" in result.stderr
