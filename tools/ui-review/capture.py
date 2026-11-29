#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Capture app screens through the control channel for mockup comparison.

Dev-only tool: it launches the DEBUG binary (the release build ignores --control),
authenticates on the loopback control port, runs a small recipe of control-channel
calls, and copies each screenshot out of `target/control/` into the review folder.

Usage:
    python3 tools/ui-review/capture.py --recipe tools/ui-review/recipes/console-no-ride.json
    python3 tools/ui-review/capture.py --all --out design/screenshots/review/round2/before

A recipe is JSON: {"screen": "console-no-ride", "theme": "light", "steps": [...]}.
Each recipe runs in its own process against its own config dir, so a ride one recipe
creates cannot leak into the next. When `theme` is set it is written as the appearance mode
and the screenshots land in the `--out` directory's `<theme>/` subdirectory.
Each step is one of:
    {"command": "<action id>"}          ui.command {"name": ...}
    {"review": "<dialog id>"}           ui.review {"dialog": ...} (the debug review seam)
    {"review": "<dialog id>", "path": "<file>"}
                                        ui.review with `path` (the CSV preview's file)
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


def config_dir(home: Path) -> Path:
    """The app's per-user config directory under *home* (`crates/rivercrossing-store/src/paths.rs`)."""
    if sys.platform == "darwin":
        return home / "Library" / "Application Support" / "RiverCrossing"
    return home / ".config" / "RiverCrossing"


def seed_settings(home: Path, theme: str | None) -> None:
    """Write the run's settings file so the app opens in *theme*, an appearance mode."""
    if theme is None:
        return
    if theme not in ("light", "dark", "system"):
        raise RuntimeError(f"unknown appearance {theme!r}; expected light, dark or system")
    directory = config_dir(home)
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "settings.json").write_text(json.dumps({"appearance": theme}) + "\n")


def launch(
    binary: Path, workspace: Path, home: Path
) -> tuple[subprocess.Popen, str, int, str]:
    """Start the app against a clean per-run config dir; return its process, host, port and token."""
    token = secrets.token_hex(32)
    # HOME plus the XDG dirs keep every per-user path inside the run's home on Linux too,
    # so a capture can never read or write the operator's real settings or database.
    env = {
        **os.environ,
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(home / ".config"),
        "XDG_DATA_HOME": str(home / ".local" / "share"),
    }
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
            return process, match.group(1), int(match.group(2)), token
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
        elif "review" in step:
            params = {"dialog": step["review"]}
            if "path" in step:
                params["path"] = step["path"]
            channel.call("ui.review", params)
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
        elif "settle" in step:
            # A queued edit (`ui.dialog.set`) is applied on the app's next pass; an access-tree
            # read forces that pass, so a confirm that follows sees the values just set.
            channel.call("ui.accessTree", {})
            if step["settle"]:
                time.sleep(float(step["settle"]) if isinstance(step["settle"], (int, float)) else 0.2)
        elif "await_dialog" in step:
            # A dialog opens on the app's next pass; setting a field before that is dropped.
            deadline = time.time() + float(step.get("timeout", 10))
            while True:
                tree = channel.call("ui.accessTree", {})
                nodes = tree.get("nodes") if isinstance(tree, dict) else None
                if any(n.get("role") == "Dialog" for n in nodes or []):
                    break
                if time.time() > deadline:
                    raise RuntimeError("no dialog opened in time")
                time.sleep(0.2)
        elif "await_present" in step:
            # Poll the access tree until the text appears (a created ride, a loaded list).
            text = step["await_present"]
            deadline = time.time() + float(step.get("timeout", 10))
            while True:
                tree = channel.call("ui.accessTree", {})
                if _tree_mentions(tree, text):
                    break
                if time.time() > deadline:
                    raise RuntimeError(f"{text!r} never appeared in the access tree")
                time.sleep(0.2)
        elif "shot" in step:
            name = step["shot"]
            # An idle, unfocused window stops presenting frames; a same-size resize asks for one.
            # A busy frame (a simulator run) can still miss the 8 s capture deadline, so retry.
            problem = None
            for attempt in range(3):
                try:
                    channel.call("ui.resize", {"width": 1480, "height": 890})
                except RuntimeError:
                    pass
                time.sleep(0.2 + 0.6 * attempt)
                try:
                    channel.call("ui.screenshot", {"path": name})
                    problem = None
                    break
                except RuntimeError as error:
                    problem = error
            if problem is not None:
                raise problem
            source = workspace / "target" / "control" / name
            if not source.is_file():
                raise RuntimeError(f"ui.screenshot did not write {source}")
            suffix = "" if name.startswith(screen) else f"-{Path(name).stem}"
            target = out / f"{screen}{suffix}.png"
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
            captured.append(target)
    return captured


def run_one(
    arguments: argparse.Namespace, recipe: dict, theme: str | None, home: Path
) -> list[Path]:
    """Launch the app for one recipe against *home* and return the captured files."""
    seed_settings(home, theme)
    out = arguments.out / theme if theme else arguments.out
    process, host, port, token = launch(arguments.binary, arguments.workspace, home)
    try:
        channel = Channel(host, port, token=token)
        try:
            files = run_recipe(channel, arguments.workspace, recipe, out)
            try:
                channel.call("ui.command", {"name": "app_quit"})
            except Exception:
                pass
            return files
        finally:
            channel.close()
    finally:
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            process.kill()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--workspace", type=Path, default=REPO)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument(
        "--home",
        type=Path,
        default=None,
        help="config dir shared by every recipe (default: a fresh one per recipe)",
    )
    parser.add_argument("--recipe", type=Path, action="append", default=[])
    parser.add_argument("--all", action="store_true", help="run every recipe in recipes/")
    parser.add_argument(
        "--theme",
        action="append",
        choices=("light", "dark"),
        default=[],
        help="appearance mode to sweep every recipe with (repeat for both themes)",
    )
    arguments = parser.parse_args()

    recipes = list(arguments.recipe)
    if arguments.all:
        recipes.extend(sorted(RECIPES.glob("*.json")))
    if not recipes:
        parser.error("give --recipe or --all")
    if not arguments.binary.is_file():
        parser.error(f"no debug binary at {arguments.binary}; run `cargo build -p rivercrossing`")

    failures = 0
    themes: list[str | None] = list(arguments.theme) or [None]
    for path in recipes:
        try:
            recipe = json.loads(path.read_text())
        except Exception as error:
            failures += 1
            print(f"FAIL {path.name}: {error}", file=sys.stderr)
            continue
        for theme in themes:
            home = arguments.home or Path(tempfile.mkdtemp(prefix="rc-capture-"))
            chosen = theme or recipe.get("theme")
            try:
                files = run_one(arguments, recipe, chosen, home)
            except Exception as error:  # one bad recipe must not stop the sweep
                failures += 1
                print(f"FAIL {path.name} ({chosen or 'default theme'}): {error}", file=sys.stderr)
                continue
            for file in files:
                try:
                    print(file.relative_to(REPO))
                except ValueError:
                    print(file)
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
