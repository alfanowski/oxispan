"""Finds an iOS simulator by name or UDID and starts it, and puts an app on it.

    python3 tools/simulator.py "iPhone 18 Pro"                        prints its UDID
    python3 tools/simulator.py <UDID> <the .app> <its identifier>     opens the app once, and closes it
"""

import re
import subprocess
import sys
import time

BOOT_TIME = 300
LINE = re.compile(r"(?P<name>.+) \((?P<udid>[^()]+)\) \((?P<state>[^()]+)\)")


def parse(text):
    """The iOS simulators as (name, udid, state, version), without the watches, the televisions and the pairs."""
    found = []
    version = None
    for line in map(str.strip, text.splitlines()):
        if line.startswith(("==", "--")):
            ios = line.startswith("-- iOS ")
            version = tuple(map(int, re.findall(r"\d+", line))) if ios else None
        elif version and (device := LINE.fullmatch(line)):
            found.append((device["name"], device["udid"], device["state"], version))
    return found


def choose(devices, wanted):
    """Its UDID, and whether it is on. A phone is there once for each system: the one that is on, or the newest."""
    devices = [device for device in devices if wanted in device[:2]]
    devices = [device for device in devices if device[2] == "Booted"] or devices
    if not devices:
        raise AssertionError(f"{wanted!r} is not an available iOS simulator")
    newest = max(device[3] for device in devices)
    devices = [device for device in devices if device[3] == newest]
    if len(devices) > 1:
        raise AssertionError(f"{wanted!r} is more than one simulator, give a UDID: {', '.join(d[1] for d in devices)}")
    return devices[0][1], devices[0][2] == "Booted"


def simctl(*words, limit=60):
    done = subprocess.run(["xcrun", "simctl", *words], capture_output=True, text=True, timeout=limit)
    if done.returncode != 0:
        raise AssertionError(f"simctl {words[0]} ended with {done.returncode}: {done.stderr.strip()}")
    return done.stdout


def start(wanted):
    """Its UDID once it has finished starting, and whether it was on before."""
    udid, on = choose(parse(simctl("list", "devices", "available")), wanted)
    simctl("bootstatus", udid, "-b", limit=BOOT_TIME)  # Starts it if it is off, and waits until it is ready.
    return udid, on


def warm(udid, app, identifier):
    """Opens the app until it does open: on a slow machine the first time can take longer than a test waits."""
    simctl("install", udid, app, limit=BOOT_TIME)
    end = time.monotonic() + BOOT_TIME
    while True:
        try:
            simctl("launch", udid, identifier, limit=120)
            break
        except (AssertionError, subprocess.TimeoutExpired) as error:
            if time.monotonic() > end:
                raise
            print(f"{identifier} did not open yet: {error}", file=sys.stderr)
            time.sleep(5)
    simctl("terminate", udid, identifier)


if __name__ == "__main__":
    try:
        if len(sys.argv) == 2:
            print(start(sys.argv[1])[0])
        elif len(sys.argv) == 4:
            warm(*sys.argv[1:])
        else:
            sys.exit(__doc__)
    except (AssertionError, subprocess.SubprocessError, OSError) as error:
        sys.exit(str(error))
