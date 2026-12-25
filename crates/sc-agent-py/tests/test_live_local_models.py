"""Opt-in smoke test for the local decision models on rand-m5."""

import json
import os
import unittest
from urllib.error import HTTPError
from urllib.request import Request as HttpRequest, urlopen


MODELS = (
    ("laya-local", "laya_local", "http://127.0.0.1:11435/v1", "2026-09-23", "laya:en"),
    (
        "decider-2b-local",
        "decider_2b_local",
        "http://127.0.0.1:18000/v1",
        "2026-09-24",
        "decider-2b-v11",
    ),
    (
        "decider-4b-local",
        "decider_4b_local",
        "http://127.0.0.1:18001/v1",
        "2026-09-24",
        "decider-4b-v2.1",
    ),
)
REQUEST = {
    "state": "evidence",
    "questions": {
        "q": {
            "type": "choice",
            "instructions": "True?",
            "criteria": {"yes": "true", "no": "false"},
        }
    },
}


def check_health(base_url: str, model_id: str) -> None:
    try:
        with urlopen(f"{base_url}/health", timeout=5) as response:
            health = json.load(response)
    except HTTPError as error:
        if error.code != 404:
            raise
        with urlopen(f"{base_url}/models", timeout=5) as response:
            models = json.load(response)["models"]
        if model_id not in {model["name"] for model in models}:
            raise AssertionError(f"{base_url} does not serve {model_id}")
    else:
        if not health.get("ok"):
            raise AssertionError(f"{base_url} health check failed: {health}")


@unittest.skipUnless(
    os.environ.get("SC_AGENT_LIVE_LOCAL_MODELS") == "1",
    "set SC_AGENT_LIVE_LOCAL_MODELS=1 on rand-m5 to run live local model checks",
)
class LiveLocalModels(unittest.TestCase):
    def test_health_then_each_model_echoes_its_configured_id(self):
        for _short, _provider, base_url, _released, model_id in MODELS:
            check_health(base_url, model_id)

        for _short, _provider, base_url, _released, model_id in MODELS:
            payload = json.dumps({**REQUEST, "model": model_id}).encode()
            request = HttpRequest(
                f"{base_url}/systemone",
                data=payload,
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urlopen(request, timeout=90) as response:
                answer = json.load(response)
            self.assertEqual(answer.get("model"), model_id)


if __name__ == "__main__":
    unittest.main()
