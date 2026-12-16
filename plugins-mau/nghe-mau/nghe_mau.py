"""Sample listening plugin for AHW (G7).

Usage: python nghe_mau.py listen

Watches the directory configured in AHW_SETTING_THU_MUC every 2 seconds:
- Emits a `job` for each new file matching `duoi` on `nghe_mau_tep_moi`.
- Resumes waiting jobs on `nghe_mau_cho_duyet` when `<key>.ok` or `<key>.loi` appears.

Known limitations of this sample:
- If two source modules watch the same folder, only the first emits a job per file (`in_flight` tracks file names globally).
- Files created while the listener is stopped are ignored on restart (`seen_files` is seeded on the first scan).
- A file still being written when scanned may be picked up immediately as a job.
"""

import json
import os
import sys
import threading

POLL_SECONDS = 2.0
SOURCE_KIND = "nghe_mau_tep_moi"
APPROVAL_SUFFIXES = (".ok", ".loi")


def log_err(message: str) -> None:
    print(message, file=sys.stderr, flush=True)


def listen() -> int:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")

    send_lock = threading.Lock()
    state_lock = threading.Lock()
    stop_event = threading.Event()
    ready_event = threading.Event()

    sources: dict[str, dict] = {}
    in_flight: set[str] = set()
    waiting: set[str] = set()
    startup_waits: set[str] = set()
    seen_ready = False

    def send(payload: dict) -> None:
        line = json.dumps(payload, ensure_ascii=False)
        with send_lock:
            sys.stdout.write(line + "\n")
            sys.stdout.flush()

    def handle_message(msg: dict) -> None:
        nonlocal sources, waiting, seen_ready
        if "blocks" in msg and isinstance(msg["blocks"], list):
            updated = {}
            for block in msg["blocks"]:
                if isinstance(block, dict) and block.get("kind") == SOURCE_KIND:
                    block_id = block.get("id")
                    if isinstance(block_id, str):
                        cfg = block.get("config")
                        updated[block_id] = cfg if isinstance(cfg, dict) else {}
            with state_lock:
                sources = updated
        elif "done" in msg:
            key = msg.get("done")
            if isinstance(key, str):
                with state_lock:
                    in_flight.discard(key)
        elif "nack" in msg:
            nack = msg.get("nack")
            if isinstance(nack, dict):
                log_err(f"nack {nack.get('key', '')}: {nack.get('reason', '')}")
        elif "wait" in msg:
            wait = msg.get("wait")
            if isinstance(wait, dict):
                key = wait.get("key")
                if isinstance(key, str):
                    with state_lock:
                        waiting.add(key)
                        if not seen_ready:
                            startup_waits.add(key)
        elif "cancel" in msg:
            key = msg.get("cancel")
            if isinstance(key, str):
                with state_lock:
                    waiting.discard(key)
                    startup_waits.discard(key)
        elif "ready" in msg:
            with state_lock:
                waiting = set(startup_waits)
                seen_ready = True
            ready_event.set()

    def read_stdin() -> None:
        try:
            while True:
                raw = sys.stdin.readline()
                if not raw:
                    break
                line = raw.strip()
                if not line:
                    continue
                try:
                    msg = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if isinstance(msg, dict):
                    handle_message(msg)
        finally:
            stop_event.set()
            ready_event.set()

    reader = threading.Thread(target=read_stdin, daemon=True)
    reader.start()

    while not stop_event.is_set() and not ready_event.wait(0.1):
        pass

    seen_files: set[str] | None = None
    warned_missing = False

    while not stop_event.is_set():
        watch_dir = os.environ.get("AHW_SETTING_THU_MUC", "").strip()
        if not watch_dir or not os.path.isdir(watch_dir):
            if not warned_missing:
                log_err("AHW_SETTING_THU_MUC is not set or does not exist; waiting")
                warned_missing = True
            stop_event.wait(POLL_SECONDS)
            continue

        warned_missing = False
        try:
            current_files = {
                entry.name for entry in os.scandir(watch_dir) if entry.is_file()
            }
        except OSError as err:
            log_err(f"failed to scan folder: {err}")
            stop_event.wait(POLL_SECONDS)
            continue

        if seen_files is None:
            seen_files = current_files
            log_err(f"watching {watch_dir} pid={os.getpid()}")
            stop_event.wait(POLL_SECONDS)
            continue

        new_files = sorted(current_files - seen_files)
        seen_files = current_files

        with state_lock:
            sources_snapshot = list(sources.items())
            waiting_snapshot = sorted(waiting)

        for name in new_files:
            if name.endswith(APPROVAL_SUFFIXES):
                continue
            for block_id, cfg in sources_snapshot:
                suffix = str(cfg.get("duoi") or "").strip()
                if suffix and not name.lower().endswith(suffix.lower()):
                    continue
                with state_lock:
                    if name in in_flight:
                        continue
                    in_flight.add(name)
                send(
                    {
                        "job": {
                            "block": block_id,
                            "key": name,
                            "outputs": {
                                "ten": name,
                                "tep": os.path.abspath(os.path.join(watch_dir, name)),
                            },
                        }
                    }
                )

        for key in waiting_snapshot:
            if f"{key}.ok" in current_files:
                with state_lock:
                    waiting.discard(key)
                send({"resume": {"key": key, "outputs": {"out": {"duyet": True}}}})
            elif f"{key}.loi" in current_files:
                with state_lock:
                    waiting.discard(key)
                send({"resume": {"key": key, "error": f"Rejected by {key}.loi"}})

        stop_event.wait(POLL_SECONDS)

    reader.join(timeout=1.0)
    return 0


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] != "listen":
        log_err("usage: python nghe_mau.py listen")
        sys.exit(2)
    sys.exit(listen())
