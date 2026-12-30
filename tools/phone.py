"""What the Android scripts need to look at and touch a phone, once.

The phone is always reached through `adb`; an answer that cannot be read is never a yes.
"""

import re
import subprocess
import sys
import time
import uuid
import xml.etree.ElementTree as ElementTree
from pathlib import Path

APP = "dev.oxispan.notes"
DRAFT = "Half a thought"
SHEET = "New note"
LIST = "Shopping list"
PATIENCE = 60
WINDOW = f"/data/local/tmp/oxispan-{uuid.uuid4()}.xml"


class Phone:
    def __init__(self, app=APP, window=WINDOW, patience=PATIENCE):
        self.app = app
        self.window = window
        self.patience = patience

    def run(self, *words):
        return subprocess.run(["adb", *words], capture_output=True, timeout=self.patience)

    def adb(self, *words):
        done = self.run(*words)
        done.check_returncode()
        return done.stdout

    def shell(self, *words):
        return self.adb("shell", *words).decode(errors="replace").strip()

    def screen(self):
        """What the app shows, by what it says; `None` while that cannot be read, which is not an empty screen."""
        self.shell("rm", "-f", self.window)  # Or an old screen could pass for this one.
        self.run("shell", "uiautomator", "dump", self.window)
        try:
            nodes = list(ElementTree.fromstring(self.run("exec-out", "cat", self.window).stdout).iter("node"))
        except ElementTree.ParseError:
            return None
        nodes = [n for n in nodes if n.get("package") == self.app]
        return {n.get(key): n for key in ("content-desc", "text") for n in nodes if n.get(key)} or None

    def until(self, what, look):
        end = time.monotonic() + self.patience
        while time.monotonic() < end:
            if (found := look()) is not None:
                return found
            time.sleep(0.2)
        raise AssertionError(f"waited {self.patience} s for {what}")

    def shown(self, *says):
        """The first screen that says all of this at once."""
        def look():
            now = self.screen()
            return now if now and all(words in now for words in says) else None

        return self.until(" and ".join(f"“{words}”" for words in says) + " on the screen", look)

    def tap(self, node):
        bounds = re.findall(r"-?\d+", node.get("bounds") or "")
        if len(bounds) != 4:
            raise AssertionError(f"no bounds on {node.get('text')!r} or {node.get('content-desc')!r}")
        left, top, right, bottom = map(int, bounds)
        self.shell("input", "tap", str((left + right) // 2), str((top + bottom) // 2))

    def start(self):
        """As the launcher does, so that Android goes back to the app it has instead of opening another."""
        main = ["-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER"]
        self.shell("am", "start", "-W", *main, "-n", f"{self.app}/.MainActivity")

    def process(self):
        """The app's process, or `None` when Android says that there is none. Any other answer is an error."""
        done = self.run("shell", "pidof", self.app)
        if done.returncode == 1 and not done.stdout.strip() and not done.stderr.strip():
            return None
        said = done.stdout.decode(errors="replace").strip()
        if done.returncode != 0 or not said.isdecimal():
            raise AssertionError(f"pidof ended with {done.returncode}: {said!r} {done.stderr!r}")
        return int(said)

    def nothing_broke(self, warning_tags=()):
        log = self.adb("logcat", "-d").decode(errors="replace")
        for sign in (f"Process: {self.app}", f"ANR in {self.app}", f">>> {self.app} <<<"):
            assert sign not in log, f"the log says “{sign}”"
        for tag in warning_tags:
            assert not re.search(rf"\bW[/ ]{re.escape(tag)}\b", log), f"the log warns from {tag}"

    def keep(self, directory):
        """What a person needs to see why. The screen that was read last is still on the phone."""
        directory = Path(directory)
        directory.mkdir(parents=True, exist_ok=True)
        for name, words in {
            "screen.png": ["exec-out", "screencap", "-p"],
            "hierarchy.xml": ["exec-out", "cat", self.window],
            "log.txt": ["logcat", "-d"],
        }.items():
            try:
                (directory / name).write_bytes(self.run(*words).stdout)
            except subprocess.TimeoutExpired as error:
                print(error, file=sys.stderr)
