"""Finds an iOS simulator by name or UDID, and starts it. Run as a script, it prints its UDID.

    python3 tools/simulator.py "iPhone 18 Pro"
"""

import re
import subprocess
import sys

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


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    try:
        print(start(sys.argv[1])[0])
    except (AssertionError, subprocess.SubprocessError, OSError) as error:
        sys.exit(str(error))
