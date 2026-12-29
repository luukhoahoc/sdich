"""Linux regression checks for actual server bind lookup observations."""

import json
import os
import importlib.util
import pathlib
import socket
import subprocess
import sys
import unittest

PROBE = pathlib.Path(__file__).resolve().parents[1] / "macos" / "fixture_probe.py"
SPEC = importlib.util.spec_from_file_location("fixture_probe", PROBE)
fixture_probe = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(fixture_probe)


class LoopbackProbeTests(unittest.TestCase):
    def run_probe(self, selection):
        return subprocess.run(
            [sys.executable, str(PROBE), selection],
            capture_output=True,
            text=True,
            timeout=10,
            env={**os.environ, "http_proxy": "", "https_proxy": "", "HTTP_PROXY": "", "HTTPS_PROXY": ""},
        )

    def test_page_and_mock_are_observed_when_actually_bound(self):
        for selection in ("page", "mock", "both"):
            with self.subTest(selection=selection):
                result = self.run_probe(selection)
                self.assertEqual(result.returncode, 0, result.stderr)
                records = [json.loads(line) for line in result.stdout.splitlines()]
                expected = ["page", "mock"] if selection == "both" else [selection]
                self.assertEqual([record["fixture"] for record in records], expected)
                for record in records:
                    self.assertTrue(record["request_ok"])
                    self.assertTrue(record["bind_lookups"])
                    self.assertEqual(record["bind_outcome"], "bound")
                    self.assertGreater(record["port"], 0)
                    self.assertEqual(record["readiness_outcome"], "ready")
                    self.assertEqual(record["http_outcome"], "ok")

    def test_mock_diagnostics_attribute_first_failed_phase(self):
        result = fixture_probe.mock_diagnostics(["BIND_OK 4321", "READY_PORT 4321"], [])
        self.assertEqual(result["bind_outcome"], "bound")
        self.assertEqual(result["port"], 4321)
        self.assertEqual(result["readiness_outcome"], "ready")
        self.assertEqual(result["http_outcome"], "not_attempted")
        self.assertEqual(result["first_failed_phase"], "http")

        result = fixture_probe.mock_diagnostics(["BIND_FAILED OSError"], ["getfqdn"])
        self.assertEqual(result["bind_error"], "OSError")
        self.assertEqual(result["readiness_outcome"], "failed")
        self.assertEqual(result["first_failed_phase"], "bind")
        self.assertEqual(result["bind_lookups"], ["getfqdn"])

    def test_mock_rejects_ready_without_a_matching_bind(self):
        for bind, ready, phase in (
            ([], "4321", "bind"),
            (["BIND_OK 65536"], "65536", "bind"),
            (["BIND_OK 4321"], "4322", "readiness"),
            (["BIND_OK 4321"], "invalid", "readiness"),
        ):
            with self.subTest(bind=bind, ready=ready):
                result = fixture_probe.mock_diagnostics([*bind, f"READY_PORT {ready}"], [])
                self.assertEqual(result["first_failed_phase"], phase)
                self.assertEqual(result["readiness_outcome"], "failed")
                self.assertEqual(result["http_outcome"], "not_attempted")

    def test_lookup_trace_matches_python_loopback_reverse_lookup(self):
        expected = []
        original = socket.gethostbyaddr

        def observe(host):
            expected.append("gethostbyaddr")
            return original(host)

        socket.gethostbyaddr = observe
        try:
            socket.getfqdn("127.0.0.1")
        finally:
            socket.gethostbyaddr = original
        result = self.run_probe("page")
        record = json.loads(result.stdout)
        self.assertIn("gethostbyaddr", expected)
        self.assertEqual(record["bind_lookups"], ["getfqdn", "gethostbyaddr"])

    def test_probe_does_not_count_mock_client_events(self):
        result = self.run_probe("mock")
        record = json.loads(result.stdout)
        self.assertEqual(record["bind_lookups"], ["getfqdn", "gethostbyaddr"])


    def test_mock_ready_handoff_uses_bound_ephemeral_port(self):
        result = self.run_probe("mock")
        self.assertEqual(result.returncode, 0, result.stderr)
        record = json.loads(result.stdout)
        self.assertEqual(record["fixture"], "mock")
        self.assertTrue(record["request_ok"])
if __name__ == "__main__":
    unittest.main()
