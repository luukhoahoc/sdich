import ctypes
import importlib
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

with tempfile.TemporaryDirectory() as temporary_directory:
    with patch.object(sys, "argv", ["app.py", temporary_directory, temporary_directory]), \
         patch.object(ctypes, "CDLL", return_value=Mock()):
        app = importlib.import_module("app")

import restart
import fixture_probe
from restart import RestartFailure, run_restart_cycles, wait_for_daemon


class RestartTests(unittest.TestCase):
    def test_status_uses_isolated_test_environment(self):
        process = Mock(pid=41, returncode=None)
        process.poll.return_value = None
        status = Mock(returncode=0, stdout='{"pid": 41}')
        environment = {"SDICH_SOCKET": "/tmp/sdich-test.sock"}
        with patch.object(restart.subprocess, "run", return_value=status) as run:
            data = wait_for_daemon(process, ["status"], environment)
        self.assertEqual(data["pid"], process.pid)
        self.assertEqual(run.call_args.kwargs["env"], environment)

    def test_wrong_pid_stops_before_dependent_work(self):
        process = Mock(pid=41, returncode=None)
        process.poll.return_value = None
        status = Mock(returncode=0, stdout='{"pid": 42}')
        quit_daemon = Mock()
        page_call = Mock()
        with patch.object(restart.subprocess, "run", return_value=status):
            with self.assertRaisesRegex(RestartFailure, "wrong daemon PID"):
                wait_for_daemon(process, ["status"], {}, clock=iter([0, 0, 0]).__next__)
        quit_daemon.assert_not_called()
        page_call.assert_not_called()

    def test_early_exit_stops_before_status(self):
        process = Mock(pid=41, returncode=7)
        process.poll.return_value = 7
        with patch.object(restart.subprocess, "run") as run:
            with self.assertRaisesRegex(RestartFailure, "exited before readiness"):
                wait_for_daemon(process, ["status"], {})
        run.assert_not_called()

    def test_timeout_stops_before_dependent_work(self):
        process = Mock(pid=41, returncode=None)
        process.poll.return_value = None
        clock = iter([0, 0, 5, 11, 11]).__next__
        page_call = Mock()
        with patch.object(restart.subprocess, "run", return_value=Mock(returncode=1)) as run:
            with self.assertRaisesRegex(RestartFailure, "readiness timed out"):
                wait_for_daemon(process, ["status"], {}, clock=clock, pause=lambda _: None)
        self.assertEqual(run.call_count, 1)
        page_call.assert_not_called()

    def test_status_timeout_is_bounded_and_retried(self):
        process = Mock(pid=41, returncode=None)
        process.poll.return_value = None
        clock = iter([0, 0, 5, 11, 11]).__next__
        with patch.object(restart.subprocess, "run", side_effect=subprocess.TimeoutExpired("status", 5)) as run:
            with self.assertRaisesRegex(RestartFailure, "readiness timed out"):
                wait_for_daemon(process, ["status"], {}, clock=clock, pause=lambda _: None)
        self.assertEqual(run.call_args.kwargs["timeout"], 5)

    def test_success_checks_pid_twice_and_quits_exact_process(self):
        primary = Mock(pid=41, returncode=0)
        contender = Mock(pid=42, returncode=0)
        primary.poll.return_value = None
        contender.wait.return_value = 0
        primary.wait.return_value = 0
        launches = Mock(side_effect=[primary, contender, primary, contender])
        quit_daemon = Mock()
        statuses = [Mock(returncode=0, stdout='{"pid": 41}')] * 4
        environment = {"SDICH_SOCKET": "/tmp/test.sock"}
        with patch.object(restart.subprocess, "run", side_effect=statuses) as run:
            records = run_restart_cycles(launches, ["status"], environment, quit_daemon, Mock(), cycles=1)
        self.assertEqual(run.call_count, 4)
        self.assertTrue(all(call.kwargs["env"] == environment for call in run.call_args_list))
        self.assertEqual(quit_daemon.call_count, 2)
        self.assertEqual([record["theme"] for record in records], ["dark", "light"])
        self.assertEqual(records[0]["pid"], 41)
        self.assertEqual(records[0]["exit"], 0)
        self.assertIn("elapsed", records[0])

    def test_nonzero_quit_records_failure_and_stops_next_cycle(self):
        process = Mock(pid=41, returncode=3)
        process.poll.return_value = None
        process.wait.return_value = 3
        contender = Mock(pid=42, returncode=0)
        contender.wait.return_value = 0
        launch = Mock(side_effect=[process, contender])
        quit_daemon = Mock()
        records = []
        status = Mock(returncode=0, stdout='{"pid": 41}')
        with patch.object(restart.subprocess, "run", return_value=status):
            with self.assertRaisesRegex(RestartFailure, "unexpected exit"):
                run_restart_cycles(launch, ["status"], {}, quit_daemon, Mock(), cycles=1,
                                   record_cycle=records.append)
        self.assertEqual(len(records), 1)
        self.assertEqual(records[0]["phase"], "quit")
        self.assertEqual(launch.call_count, 2)
        quit_daemon.assert_called_once_with(41)

    def test_readiness_failure_cleans_up_and_records_without_quit_or_next_cycle(self):
        process = Mock(pid=41, returncode=None)
        process.poll.return_value = None
        launch = Mock(return_value=process)
        quit_daemon = Mock()
        records = []
        status = Mock(returncode=0, stdout='{"pid": 99}')
        with patch.object(restart.subprocess, "run", return_value=status):
            with self.assertRaisesRegex(RestartFailure, "wrong daemon PID"):
                run_restart_cycles(launch, ["status"], {}, quit_daemon, Mock(), cycles=2,
                                   record_cycle=records.append)
        process.kill.assert_called_once_with()
        process.wait.assert_called_once_with()
        quit_daemon.assert_not_called()
        launch.assert_called_once_with()
        self.assertEqual(records[0]["phase"], "readiness")

    def test_contender_timeout_is_killed_and_primary_is_cleaned(self):
        primary = Mock(pid=41, returncode=None)
        primary.poll.return_value = None
        contender = Mock(pid=42, returncode=None)
        contender.wait.side_effect = [subprocess.TimeoutExpired("daemon", 5), 0]
        launches = Mock(side_effect=[primary, contender])
        status = Mock(returncode=0, stdout='{"pid": 41}')
        with patch.object(restart.subprocess, "run", return_value=status):
            with self.assertRaisesRegex(RestartFailure, "second launch did not exit"):
                run_restart_cycles(launches, ["status"], {}, Mock(), Mock(), cycles=1)
        contender.kill.assert_called_once_with()
        primary.kill.assert_called_once_with()
        primary.wait.assert_called_once_with()

    def test_cleanup_quit_failure_kills_only_owned_daemon_and_stops_servers(self):
        daemon = Mock(pid=41, returncode=None)
        daemon.poll.return_value = None
        mock_process = Mock()
        page_server = Mock()
        with patch.object(app, "quit_verified", side_effect=RestartFailure("status unavailable")):
            errors = app.cleanup(daemon, mock_process, page_server)
        daemon.kill.assert_called_once_with()
        daemon.wait.assert_called_once_with()
        mock_process.kill.assert_called_once_with()
        mock_process.wait.assert_called_once_with()
        page_server.shutdown.assert_called_once_with()
        page_server.server_close.assert_called_once_with()
        self.assertEqual(len(errors), 1)
        self.assertIn("status unavailable", errors[0])

    def test_cleanup_continues_when_daemon_and_mock_cleanup_fail(self):
        daemon = Mock(pid=41, returncode=None)
        daemon.poll.return_value = None
        daemon.kill.side_effect = OSError("kill failed")
        mock_process = Mock()
        mock_process.kill.side_effect = OSError("mock stop failed")
        page_server = Mock()
        with patch.object(app, "quit_verified", side_effect=RestartFailure("wrong pid")):
            errors = app.cleanup(daemon, mock_process, page_server)
        self.assertEqual(len(errors), 3)
        self.assertTrue(any("wrong pid" in error for error in errors))
        self.assertTrue(any("kill failed" in error for error in errors))
        self.assertTrue(any("mock stop failed" in error for error in errors))
        page_server.shutdown.assert_called_once_with()

    def test_cleanup_accepts_resources_not_acquired(self):
        self.assertEqual(app.cleanup(None, None, None), [])

    def test_cleanup_skips_shutdown_and_closes_server_when_thread_start_fails(self):
        page_server = Mock()
        errors = app.cleanup(None, None, page_server, page_thread_started=False)
        page_server.shutdown.assert_not_called()
        page_server.server_close.assert_called_once_with()
        self.assertEqual(errors, [])

    def test_cleanup_closes_server_when_shutdown_fails(self):
        page_server = Mock()
        page_server.shutdown.side_effect = OSError("shutdown failed")
        errors = app.cleanup(None, None, page_server, page_thread_started=True)
        page_server.shutdown.assert_called_once_with()
        page_server.server_close.assert_called_once_with()
        self.assertEqual(errors, ["page server shutdown: shutdown failed"])

    def test_own_windows_stops_lifecycle_after_startup_failure(self):
        app.readiness_failed = False
        app.daemon = Mock(pid=41)
        with patch.object(app, "sdich"), patch.object(app, "settings"), \
             patch.object(app, "start", side_effect=RestartFailure("not ready")), \
             patch.object(app, "lifecycle") as lifecycle:
            with self.assertRaisesRegex(RestartFailure, "not ready"):
                app.own_windows()
        self.assertTrue(app.readiness_failed)
        lifecycle.assert_not_called()

    def test_main_closes_server_when_thread_start_fails(self):
        app.daemon = None
        app.failed.clear()
        pages = Mock()
        with patch.object(app.subprocess, "run", return_value=None), \
             patch.object(app.http.server, "ThreadingHTTPServer", return_value=pages), \
             patch.object(app.threading.Thread, "start", side_effect=RuntimeError("thread start failed")), \
             patch.object(app, "run_restart_cycles", return_value=[]), \
             patch.object(app, "settings"):
            result = app.main()
        self.assertEqual(result, 1)
        pages.shutdown.assert_not_called()
        pages.server_close.assert_called_once_with()

    def test_main_cleans_resources_when_daemon_start_fails(self):
        app.daemon = None
        app.failed.clear()
        pages = Mock()
        mock_process = Mock()
        with patch.object(app.subprocess, "run", return_value=None), \
             patch.object(app.http.server, "ThreadingHTTPServer", return_value=pages), \
             patch.object(app.subprocess, "Popen", return_value=mock_process), \
             patch.object(app, "run_restart_cycles", return_value=[]), \
             patch.object(app, "settings"), \
             patch.object(app, "start", side_effect=RestartFailure("readiness timeout")), \
             patch.object(app, "cleanup", return_value=[]) as cleanup:
            result = app.main()
        self.assertEqual(result, 1)
        cleanup.assert_called_once_with(app.daemon, mock_process, pages, True)

    def test_setup_failure_survives_cleanup_failures(self):
        app.daemon = None
        app.failed.clear()
        mock_process = Mock()
        with patch.object(app.subprocess, "run", return_value=None), \
             patch.object(app.http.server, "ThreadingHTTPServer", return_value=Mock()), \
             patch.object(app.subprocess, "Popen", return_value=mock_process), \
             patch.object(app, "run_restart_cycles", return_value=[]), \
             patch.object(app, "settings"), \
             patch.object(app, "start", side_effect=RestartFailure("readiness timeout")), \
             patch.object(app, "cleanup", return_value=["mock stop: failed"]):
            result = app.main()
        self.assertEqual(result, 1)
        self.assertIn("GUI setup or startup", app.failed)
        self.assertIn("cleanup", app.failed)


    def test_mock_failure_reaps_process(self):
        process = Mock()
        process.poll.return_value = None
        process.stdout = Mock()
        process.stdout.fileno.return_value = 9
        process.stdout.close = Mock()
        process.wait.side_effect = [subprocess.TimeoutExpired("mock", 3), 0]
        process.kill = Mock()
        with patch.object(fixture_probe.subprocess, "Popen", return_value=process):
            with patch.object(fixture_probe.tempfile, "TemporaryDirectory") as temporary:
                temporary.return_value.__enter__.return_value = "/tmp/private-test"
                with patch.object(fixture_probe.time, "monotonic", side_effect=[0, 4]):
                    with patch.object(fixture_probe.select, "select", return_value=([], [], [])):
                        result = fixture_probe.mock_server()
        self.assertEqual(result["first_failed_phase"], "bind")
        self.assertFalse(result["request_ok"])
        process.kill.assert_called_once_with()
        process.wait.assert_called_with(timeout=3)
        process.stdout.close.assert_called_once_with()

    def test_fixture_reports_do_not_share_other_tabs(self):
        app.report.clear()
        app.active_fixture = "chrome-page"
        handler = app.Pages.__new__(app.Pages)
        handler.path = "/report?fixture=safari-page"
        stale = b'{"value":"stale","focused":false}'
        handler.headers = {"content-length": str(len(stale))}
        handler.rfile = Mock()
        handler.rfile.read.return_value = stale
        handler.send_response = Mock()
        handler.end_headers = Mock()
        handler.do_POST()
        self.assertEqual(app.report, {})
        handler.path = "/report?fixture=chrome-page"
        current = b'{"value":"current","focused":true}'
        handler.headers = {"content-length": str(len(current))}
        handler.rfile.read.return_value = current
        handler.do_POST()
        self.assertEqual(app.report, {"value": "current", "focused": True, "fixture": "chrome-page"})

    def test_password_fixture_reports_focus_without_password_value(self):
        for path, focused in (("password", True), ("password", False)):
            app.report.clear()
            with patch.object(app.subprocess, "run") as run, \
                 patch.object(app, "click"), patch.object(app.time, "sleep"), \
                 patch.object(app, "until", side_effect=lambda _seconds, predicate: (app.report.update({"fixture": "chrome-password", "password": True, "focused": focused, "left": 1, "top": 2}) or predicate())):
                if focused:
                    browser = app.Browser("chrome", path)
                    self.assertEqual(browser.fixture, "chrome-password")
                    self.assertNotIn("value", app.report)
                    self.assertEqual(run.call_count, 2)
                else:
                    with self.assertRaisesRegex(RuntimeError, "BLOCKED:.*did not focus"):
                        app.Browser("chrome", path)
                    self.assertEqual(run.call_count, 2)
                self.assertTrue(all(call.args[0][0] == "open" for call in run.call_args_list))

    def test_mock_ready_handoff_reads_coalesced_records(self):
        chunks = [b"BIND_LOOKUP getfqdn\nBIND_LOOKUP gethostbyaddr\nBIND_OK 43210\nREADY_PORT 43210\n"]
        self._assert_mock_ready_handoff(chunks)
        self._assert_mock_ready_handoff([b"BIND_LOOKUP getfqdn\n", b"BIND_LOOKUP gethostbyaddr\nBIND_OK 43210\nREADY_PORT 43210\n"])

    def _assert_mock_ready_handoff(self, chunks):
        process = Mock()
        process.stdout.fileno.return_value = 17
        process.poll.return_value = None
        with patch.object(fixture_probe.tempfile, "TemporaryDirectory") as temporary, \
             patch.object(fixture_probe.subprocess, "Popen", return_value=process), \
             patch.object(fixture_probe.select, "select", side_effect=[([17], [], []) for _ in chunks]), \
             patch.object(fixture_probe.os, "read", side_effect=chunks), \
             patch.object(fixture_probe, "loopback_open") as open_url:
            temporary.return_value.__enter__.return_value = "/tmp/private-test"
            response = Mock()
            open_url.return_value.__enter__.return_value = response
            with patch.object(fixture_probe.json, "load", return_value={"choices": [{"message": {"content": "[dịch] fixture"}}]}):
                result = fixture_probe.mock_server()
        self.assertEqual(result["bind_lookups"], ["getfqdn", "gethostbyaddr"])
        self.assertTrue(result["request_ok"])
        self.assertEqual(open_url.call_count, 1)


if __name__ == "__main__":
    unittest.main()
