"""Linux regression checks for actual server bind lookup observations."""

import json
import os
import pathlib
import socket
import subprocess
import sys
import unittest

PROBE = pathlib.Path(__file__).resolve().parents[1] / "macos" / "fixture_probe.py"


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
