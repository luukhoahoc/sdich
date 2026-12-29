"""Bounded daemon startup and independent restart-cycle checks."""

import json
import subprocess
import time

STATUS_TIMEOUT = 5
READINESS_TIMEOUT = 10
POLL_INTERVAL = 0.1


class RestartFailure(RuntimeError):
    """A daemon restart cycle did not satisfy its lifecycle contract."""


def wait_for_daemon(process, status_command, environment, timeout=READINESS_TIMEOUT,
                    clock=time.monotonic, pause=time.sleep):
    """Wait for status from the test environment to report this process PID."""
    deadline = clock() + timeout
    phase = "spawned"
    last_status = "not available"
    while clock() < deadline:
        if process.poll() is not None:
            raise RestartFailure(
                f"daemon exited before readiness: pid={process.pid} exit={process.returncode} "
                f"phase={phase} socket=unknown status={last_status}"
            )
        phase = "status"
        remaining = deadline - clock()
        if remaining <= 0:
            break
        try:
            result = subprocess.run(status_command, env=environment, capture_output=True, text=True,
                                    timeout=min(STATUS_TIMEOUT, remaining))
        except subprocess.TimeoutExpired:
            last_status = "status timed out"
        else:
            if result.returncode == 0:
                try:
                    data = json.loads(result.stdout)
                except json.JSONDecodeError:
                    last_status = "invalid status JSON"
                else:
                    last_status = f"reported_pid={data.get('pid')}"
                    if data.get("pid") == process.pid:
                        return data
                    raise RestartFailure(
                        f"wrong daemon PID: spawned={process.pid} reported={data.get('pid')} "
                        f"exit={process.poll()} phase={phase} socket=unknown"
                    )
            else:
                last_status = f"status exit={result.returncode}"
        pause(min(POLL_INTERVAL, max(0, deadline - clock())))
    raise RestartFailure(
        f"daemon readiness timed out: pid={process.pid} exit={process.poll()} "
        f"phase={phase} socket=unknown status={last_status} timeout={timeout}s"
    )



def run_restart_cycles(launch, status_command, environment, quit_daemon, set_appearance,
                       cycles=10, socket_state=lambda: "unknown", record_cycle=lambda record: None):
    """Run fixed-theme then alternating-theme restarts without GUI interactions."""
    completed = []
    themes = ["dark"] * cycles + ["light" if index % 2 == 0 else "dark" for index in range(cycles)]
    for cycle, theme in enumerate(themes, 1):
        started = time.monotonic()
        process = None
        phase = "appearance"
        try:
            set_appearance(theme)
            phase = "launch"
            process = launch()
            phase = "readiness"
            data = wait_for_daemon(process, status_command, environment)
            phase = "singleton"
            contender = launch()
            try:
                contender.wait(timeout=STATUS_TIMEOUT)
            except subprocess.TimeoutExpired as error:
                contender.kill()
                contender.wait()
                raise RestartFailure(
                    f"second launch did not exit: primary_pid={process.pid} contender_pid={contender.pid} "
                    f"exit={contender.returncode} phase=singleton socket=unknown"
                ) from error
            if contender.returncode != 0:
                raise RestartFailure(
                    f"second launch failed: primary_pid={process.pid} contender_pid={contender.pid} "
                    f"exit={contender.returncode} phase=singleton socket=unknown"
                )
            confirmed = wait_for_daemon(process, status_command, environment)
            if confirmed.get("pid") != data.get("pid"):
                raise RestartFailure(f"singleton changed daemon PID: initial={data.get('pid')} "
                                     f"current={confirmed.get('pid')} phase=singleton")
            phase = "quit"
            quit_daemon(process.pid)
            process.wait(timeout=READINESS_TIMEOUT)
            if process.returncode != 0:
                raise RestartFailure(f"daemon quit with unexpected exit: pid={process.pid} "
                                     f"exit={process.returncode} phase=quit socket=unknown")
            record = {"cycle": cycle, "theme": theme, "pid": process.pid, "exit": process.returncode,
                      "socket": socket_state(), "phase": "complete"}
        except Exception as error:
            if process is not None and process.poll() is None:
                process.kill()
                process.wait()
            record = {"cycle": cycle, "theme": theme,
                      "pid": process.pid if process is not None else None,
                      "exit": process.returncode if process is not None else None,
                      "socket": socket_state(), "phase": phase,
                      "error": str(error), "elapsed": round(time.monotonic() - started, 2)}
            record_cycle(record)
            completed.append(record)
            raise RestartFailure(f"cycle={cycle} theme={theme}: {error}; recorded={record}") from error
        record["elapsed"] = round(time.monotonic() - started, 2)
        record_cycle(record)
        completed.append(record)
    return completed
