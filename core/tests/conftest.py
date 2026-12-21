from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "core"
if str(CORE) not in sys.path:
    sys.path.insert(0, str(CORE))

FIXTURE_PATH = ROOT / "models" / "conformance.json"


@pytest.fixture(scope="session")
def fixture() -> dict:
    return json.loads(FIXTURE_PATH.read_text())
