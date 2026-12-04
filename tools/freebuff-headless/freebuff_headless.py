#!/usr/bin/env python3
"""Headless driver for the Freebuff CLI.

Freebuff ships a TUI with no prompt flag and no non-interactive mode
(CodebuffAI/freebuff#947). This drives the real CLI through a pseudo-terminal:
it types the prompt, waits for the persisted transcript to go quiet, prints the
final assistant text, and exits. Same CLI, same account, no reimplementation.

    python3 tools/freebuff-headless/freebuff_headless.py \
        --cwd . --prompt-file .claude/cycle-prompt.md --timeout 10

Exit codes: 0 cycle completed, 2 boot timed out, 3 run timed out.
"""

from __future__ import annotations

import argparse
import fcntl
import json
import os
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import termios
import time
import uuid
from pathlib import Path

CHAT_ROOT = Path.home() / ".config" / "manicode" / "projects"


def chat_root(home: str | None) -> Path:
    return Path(home) / ".config" / "manicode" / "projects" if home else CHAT_ROOT


READY = "Enter a coding task"
ANSI = re.compile(r"\x1b\[[0-9;?]*[a-zA-Z]|\x1b\][^\x07]*\x07|\x1b[()][A-Z0-9]")


def project_dir(cwd: Path, home: str | None = None) -> Path:
    """Where the CLI keeps chats for a working directory."""
    root = chat_root(home)
    direct = root / cwd.name
    if direct.is_dir():
        return direct
    newest = None
    for candidate in root.glob("*"):
        chats = candidate / "chats"
        if not chats.is_dir():
            continue
        stamp = max((p.stat().st_mtime for p in chats.iterdir()), default=0)
        if newest is None or stamp > newest[0]:
            newest = (stamp, candidate)
    return newest[1] if newest else direct


def reset_chats(chats: Path) -> None:
    """Start every cycle in a fresh transcript.

    The TUI resumes the newest chat for the working directory. Left alone it
    keeps appending to one conversation, and once that file reaches tens of
    megabytes every boot pays for loading it.
    """
    removed = 0
    for entry in chats.iterdir():
        if (entry / "chat-messages.json").is_file():
            shutil.rmtree(entry, ignore_errors=True)
            removed += 1
    if removed:
        print(f"[freebuff-headless] cleared {removed} old chat(s)", file=sys.stderr)


def client_command(cwd: Path) -> list[str]:
    """The native binary when present: the npm launcher adds ~7s of boot."""
    native = Path.home() / ".config" / "manicode" / "freebuff"
    exe = str(native) if native.is_file() and os.access(native, os.X_OK) else "freebuff"
    return [exe, "--cwd", str(cwd), "--trust-agents"]


def strip_ansi(data: bytes) -> str:
    return ANSI.sub("", data.decode("utf-8", "replace"))


def read_master(master: int, seconds: float) -> bytes:
    out = b""
    end = time.time() + seconds
    while time.time() < end:
        ready, _, _ = select.select([master], [], [], 0.2)
        if not ready:
            continue
        try:
            chunk = os.read(master, 65536)
        except OSError:
            break
        if not chunk:
            break
        out += chunk
        end = time.time() + seconds
    return out


def wait_ready(master: int, timeout: float) -> bool:
    tail = b""
    end = time.time() + timeout
    while time.time() < end:
        ready, _, _ = select.select([master], [], [], 0.1)
        if ready:
            try:
                tail = (tail + os.read(master, 65536))[-16384:]
            except OSError:
                break
        if READY in strip_ansi(tail):
            return True
    return False


def find_chat_with(chats: Path, marker: str, timeout: float) -> Path | None:
    """The chat holding our marker, whether the TUI resumed or started one."""
    end = time.time() + timeout
    while time.time() < end:
        for entry in chats.iterdir() if chats.is_dir() else []:
            for message in read_messages(entry):
                if marker in str(message.get("content", "")):
                    return entry
        time.sleep(0.5)
    return None


def read_messages(chat: Path) -> list[dict]:
    try:
        data = json.loads((chat / "chat-messages.json").read_text())
    except (OSError, json.JSONDecodeError):
        return []
    return data if isinstance(data, list) else []


def completed(chat: Path) -> bool:
    """A run is done when the newest AI message says so."""
    for message in reversed(read_messages(chat)):
        if message.get("variant") == "ai":
            return bool(message.get("isComplete"))
    return False


def final_text(chat: Path) -> str:
    for message in reversed(read_messages(chat)):
        if message.get("variant") != "ai":
            continue
        parts = [
            str(block.get("content", ""))
            for block in message.get("blocks") or []
            if block.get("type") == "text" and block.get("content")
        ]
        if not parts and message.get("content"):
            parts = [str(message["content"])]
        return "\n".join(parts).strip()
    return ""


def run(
    cwd: Path,
    prompt: str,
    boot_timeout: float,
    run_timeout: float,
    idle: float,
    home: str | None = None,
    timings: bool = False,
    progress: bool = False,
) -> int:
    chats = project_dir(cwd, home) / "chats"
    chats.mkdir(parents=True, exist_ok=True)
    if os.environ.get("FREEBUFF_FRESH_CHATS") == "1":
        reset_chats(chats)

    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 48, 140, 0, 0))
    env = dict(os.environ, TERM="xterm-256color")
    if home:
        env["HOME"] = home
    proc = subprocess.Popen(
        client_command(cwd),
        stdin=slave,
        stdout=slave,
        stderr=slave,
        env=env,
        preexec_fn=os.setsid,
        close_fds=True,
    )
    os.close(slave)

    try:
        booted = time.time()
        if not wait_ready(master, boot_timeout):
            print("[freebuff-headless] TUI did not reach its prompt", file=sys.stderr)
            return 2
        if timings:
            print(
                f"[freebuff-headless] TUI ready in {time.time() - booted:.1f}s",
                file=sys.stderr,
            )

        time.sleep(0.3)
        # The marker goes first so transcript truncation cannot hide it, and
        # it survives resume/new-chat behaviour when older chats exist.
        marker = f"cycle:{uuid.uuid4().hex[:12]}"
        body = f"{marker}\n\n{prompt}".encode()
        # Bracketed paste keeps the prompt's newlines from submitting early.
        os.write(master, b"\x1b[200~" + body + b"\x1b[201~")
        time.sleep(0.3)
        os.write(master, b"\r")
        submitted = time.time()

        chat = None
        deadline = time.time() + 30
        last_enter = time.time()
        while time.time() < deadline:
            read_master(master, 0.25)
            chat = find_chat_with(chats, marker, 0.05)
            if chat is not None:
                if timings:
                    print(
                        f"[freebuff-headless] submitted in {time.time() - submitted:.1f}s",
                        file=sys.stderr,
                    )
                break
            if time.time() - last_enter > 1.5:
                os.write(master, b"\r")
                last_enter = time.time()
        if chat is None:
            print("[freebuff-headless] no transcript appeared", file=sys.stderr)
            return 2

        last_size = -1
        last_progress = ""
        last_change = time.time()
        end = float("inf") if run_timeout <= 0 else time.time() + run_timeout
        while time.time() < end:
            read_master(master, 0.5)  # drain the PTY so the TUI never blocks
            size = (chat / "chat-messages.json").stat().st_size
            if size != last_size:
                last_size = size
                last_change = time.time()
            if progress:
                now = final_text(chat).replace("\n", " ").strip()
                if now and now != last_progress:
                    last_progress = now
                    print(f"[freebuff] {now[-300:]}", flush=True)
            if completed(chat):
                break
            if time.time() - last_change > idle:
                break
            if proc.poll() is not None:
                break

        text = final_text(chat)
        if text:
            print(text)
        return 0 if text else 3
    finally:
        try:
            os.write(master, b"\x03\x03")
        except OSError:
            pass
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        except (OSError, ProcessLookupError):
            pass
        try:
            proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
            except (OSError, ProcessLookupError):
                pass


def main() -> int:
    parser = argparse.ArgumentParser(description="Drive one Freebuff cycle headlessly.")
    parser.add_argument("--cwd", default=".")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--prompt")
    group.add_argument("--prompt-file")
    parser.add_argument("--boot-timeout", type=float, default=10)
    parser.add_argument("--timeout", type=float, default=0)
    parser.add_argument("--idle", type=float, default=10)
    parser.add_argument("--home", help="HOME for the CLI, isolating its chat history")
    parser.add_argument(
        "--timings", action="store_true", help="Print phase timings to stderr"
    )
    parser.add_argument(
        "--progress", action="store_true", help="Stream the cycle's text to stdout"
    )
    args = parser.parse_args()

    cwd = Path(args.cwd).resolve()
    prompt = (
        args.prompt if args.prompt is not None else Path(args.prompt_file).read_text()
    )
    if not prompt.strip():
        print("[freebuff-headless] empty prompt", file=sys.stderr)
        return 2
    return run(
        cwd,
        prompt,
        args.boot_timeout,
        args.timeout,
        args.idle,
        args.home,
        args.timings,
        args.progress,
    )


if __name__ == "__main__":
    sys.exit(main())
