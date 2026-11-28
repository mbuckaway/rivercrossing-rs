#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Capture app screens through the control channel for mockup comparison.

Dev-only tool: it launches the DEBUG binary (the release build ignores --control),
authenticates on the loopback control port, runs a small recipe of control-channel
calls, and copies each screenshot out of `target/control/` into the review folder.

Usage:
    python3 tools/ui-review/capture.py --recipe tools/ui-review/recipes/console-no-ride.json
    python3 tools/ui-review/capture.py --all

A recipe is JSON: {"screen": "console-no-ride", "theme": "light", "steps": [...]}.
Each step is one of:
    {"command": "<action id>"}          ui.command {"name": ...}
    {"click": {"label": "Riders"}}      ui.click {"selector": <selector>}
    {"set": {"label": "...", "value": "..."}}   ui.set
    {"wait": 0.3}                       sleep, to let a queued command land
    {"shot": "console-no-ride.png"}     ui.screenshot then copy to --out
The selector is passed through verbatim; see the automation selector type.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DEFAULT_BIN = REPO / "target" / "debug" / "RiverCrossing"
DEFAULT_OUT = REPO / "design" / "screenshots" / "review"
RECIPES = Path(__file__).resolve().parent / "recipes"
LISTEN = re.compile(r"control server listening on ([0-9.]+):(\d+)")


class Channel:
    """One authenticated control-channel connection."""

    def __init__(self, host: str, port: int, token: str) -> None:
        import socket

        self.sock = socket.create_connection((host, port), timeout=30)
        self.stream = self.sock.makefile("rwb")
        self.next_id = 1
        self.call("auth", {"token": token})

    def call(self, method: str, params: dict) -> dict:
        request = {"id": self.next_id, "method": method, "params": params}
        self.next_id += 1
        self.stream.write((json.dumps(request) + "\n").encode())
        self.stream.flush()
        line = self.stream.readline()
        if not line:
            raise RuntimeError(f"the app closed the connection during {method}")
        reply = json.loads(line)
        if not reply.get("ok"):
            raise RuntimeError(f"{method} failed: {reply.get('error')}")
        return reply.get("result")

    def close(self) -> None:
        try:
            self.stream.close()
            self.sock.close()
        except OSError:
            pass


def launch(binary: Path, workspace: Path, home: Path) -> tuple[subprocess.Popen, str, int]:
    """Start the app against a clean per-run config dir; return its process, host and port."""
    token = secrets.token_hex(32)
    env = {**os.environ, "HOME": str(home)}
    process = subprocess.Popen(
        [str(binary), "--control", "0", "--control-token", token],
        cwd=workspace,
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
    )
    deadline = time.time() + 60
    while time.time() < deadline:
        line = process.stderr.readline()
        if not line:
            if process.poll() is not None:
                break
            continue
        match = LISTEN.search(line)
        if match:
            return process, match.group(1), int(match.group(2))
    process.kill()
    raise RuntimeError("the control server never announced its port")


def _tree_mentions(tree: object, text: str) -> bool:
    """Return whether any access-tree node's name or value equals *text*."""
    nodes = tree.get("nodes") if isinstance(tree, dict) else None
    if not isinstance(nodes, list):
        return False
    return any(
        isinstance(node, dict)
        and (node.get("name") == text or node.get("value") == text)
        for node in nodes
    )


def run_recipe(channel: Channel, workspace: Path, recipe: dict, out: Path) -> list[Path]:
    """Run one recipe and return the captured files."""
    captured: list[Path] = []
    screen = recipe.get("screen", "screen")
    # A prior recipe may have left a dialog open; clear the stack before this one runs.
    for _ in range(6):
        try:
            channel.call("ui.dialog.cancel", {})
        except RuntimeError:
            break
    for step in recipe.get("steps", []):
        if "command" in step:
            channel.call("ui.command", {"name": step["command"]})
        elif "click" in step:
            channel.call("ui.click", {"selector": step["click"]})
        elif "click_first" in step:
            spec = step["click_first"]
            role = spec["role"]
            pattern = spec.get("pattern")
            tree = channel.call("ui.accessTree", {})
            nodes = tree.get("nodes") if isinstance(tree, dict) else None
            names = [
                node.get("name")
                for node in (nodes or [])
                if isinstance(node, dict)
                and node.get("role") == role
                and isinstance(node.get("name"), str)
                and (pattern is None or re.search(pattern, node["name"]))
            ]
            label = next((name for name in names if names.count(name) == 1), None)
            if label is None:
                raise RuntimeError(f"no unique {role!r} node matching {pattern!r}")
            channel.call("ui.click", {"selector": {"role": role, "label": label}})
        elif "set" in step:
            channel.call("ui.set", step["set"])
        elif "dialog_set" in step:
            channel.call("ui.dialog.set", step["dialog_set"])
        elif "dialog_confirm" in step:
            channel.call("ui.dialog.confirm", {})
        elif "dialog_cancel" in step:
            channel.call("ui.dialog.cancel", {})
        elif "try_command" in step:
            try:
                channel.call("ui.command", {"name": step["try_command"]})
            except RuntimeError:
                pass
        elif "try_dialog_confirm" in step:
            try:
                channel.call("ui.dialog.confirm", {})
            except RuntimeError:
                pass
        elif "assert_absent" in step:
            tree = channel.call("ui.accessTree", {})
            if _tree_mentions(tree, step["assert_absent"]):
                raise RuntimeError(
                    f"expected {step['assert_absent']!r} to be absent from the access tree"
                )
        elif "assert_present" in step:
            tree = channel.call("ui.accessTree", {})
            if not _tree_mentions(tree, step["assert_present"]):
                raise RuntimeError(
                    f"expected {step['assert_present']!r} to be present in the access tree"
                )
        elif "delete_first_ride" in step:
            prefix = step["delete_first_ride"].get("prefix", "GORBA Test Ride #")
            tree = channel.call("ui.accessTree", {})
            nodes = tree.get("nodes") if isinstance(tree, dict) else None
            name = None
            for node in nodes or []:
                if isinstance(node, dict) and node.get("role") == "ListItem":
                    label = node.get("name")
                    if isinstance(label, str) and label.startswith(prefix):
                        name = label
                        break
            if name is None:
                raise RuntimeError(f"no ride row starting with {prefix!r}")
            channel.call("ui.click", {"selector": {"role": "ListItem", "label": name}})
            channel.call("ui.click", {"selector": {"role": "Button", "label": "Delete"}})
            channel.call("ui.dialog.set", {"field": "confirm_name_input", "value": name})
            channel.call("ui.dialog.confirm", {})
            time.sleep(float(step.get("settle", 1.5)))
            after = channel.call("ui.accessTree", {})
            nodes = after.get("nodes") if isinstance(after, dict) else None
            still = any(
                isinstance(node, dict)
                and node.get("role") == "ListItem"
                and node.get("name") == name
                for node in (nodes or [])
            )
            if still:
                raise RuntimeError(f"the deleted ride {name!r} is still in the library")
        elif "wait" in step:
            time.sleep(float(step["wait"]))
        elif "shot" in step:
            name = step["shot"]
            # An idle, unfocused window stops presenting frames; a same-size resize asks for one.
            try:
                channel.call("ui.resize", {"width": 1480, "height": 890})
            except RuntimeError:
                pass
            time.sleep(0.2)
            channel.call("ui.screenshot", {"path": name})
            source = workspace / "target" / "control" / name
            if not source.is_file():
                raise RuntimeError(f"ui.screenshot did not write {source}")
            suffix = "" if name.startswith(screen) else f"-{Path(name).stem}"
            target = out / f"{screen}{suffix}.png"
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
            captured.append(target)
    return captured


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--workspace", type=Path, default=REPO)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument(
        "--home",
        type=Path,
        default=None,
        help="config dir for the run (default: a fresh temp dir, so captures are deterministic)",
    )
    parser.add_argument("--recipe", type=Path, action="append", default=[])
    parser.add_argument("--all", action="store_true", help="run every recipe in recipes/")
    arguments = parser.parse_args()

    recipes = list(arguments.recipe)
    if arguments.all:
        recipes.extend(sorted(RECIPES.glob("*.json")))
    if not recipes:
        parser.error("give --recipe or --all")
    if not arguments.binary.is_file():
        parser.error(f"no debug binary at {arguments.binary}; run `cargo build -p rivercrossing`")

    home = arguments.home or Path(tempfile.mkdtemp(prefix="rc-capture-"))
    process, host, port = launch(arguments.binary, arguments.workspace, home)
    failures = 0
    try:
        channel = Channel(host, port, token=process.args[-1])
        try:
            for path in recipes:
                recipe = json.loads(path.read_text())
                try:
                    files = run_recipe(channel, arguments.workspace, recipe, arguments.out)
                except Exception as error:  # one bad recipe must not stop the sweep
                    failures += 1
                    print(f"FAIL {path.name}: {error}", file=sys.stderr)
                    continue
                for file in files:
                    print(file.relative_to(REPO))
            try:
                channel.call("ui.command", {"name": "app_quit"})
            except Exception:
                pass
        finally:
            channel.close()
    finally:
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            process.kill()
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
