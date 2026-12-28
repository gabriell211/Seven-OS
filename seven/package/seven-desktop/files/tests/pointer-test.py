#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Drive pointer-client on a dedicated 1280x800 Xvfb display only."""
import os
import subprocess
import sys
import time
from collections import namedtuple

Snapshot = namedtuple("Snapshot", "inside x y moves dx dy down up locks unlocks confines unconfines")

def input_event(*args):
    subprocess.run(["xdotool", *map(str, args)], check=True, timeout=5)
    time.sleep(.14)

def read(client, cmd="status"):
    if cmd:
        client.stdin.write(cmd + "\n")
        client.stdin.flush()
    line = client.stdout.readline()
    assert line, f"test client exited during {cmd}"
    sample = Snapshot(*map(int, line.split()))
    print(cmd or "mapped", sample, flush=True)
    return sample

if not os.environ.get("SEVEN_TEST_DISPLAY"):
    sys.exit("Use run-graphics.sh to create an isolated Xvfb display.")
client = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
try:
    read(client, "")
    time.sleep(.3)
    input_event("mousemove", 650, 360, "click", 1)
    start = read(client)
    assert start.inside and (start.x, start.y) == (210, 162), start
    assert start.down == start.up == 1
    assert read(client, "lock").locks == 1
    before = read(client, "reset")
    input_event("mousemove_relative", 18, 3)
    input_event("click", 1)
    locked = read(client)
    assert (locked.dx, locked.dy) == (18, 3) and locked.moves == before.moves
    assert (locked.x, locked.y) == (start.x, start.y)
    assert locked.down == locked.up == 2
    input_event("key", "ctrl+alt+Escape")
    assert read(client).unlocks == 1
    input_event("click", 1)
    assert read(client).locks == 2
    read(client, "unlock")
    assert read(client, "confine").confines == 1
    input_event("mousemove_relative", 15, 0)
    clipped = read(client)
    assert clipped.inside and clipped.x == start.x + 8 and clipped.y == start.y
    assert not read(client, "empty").unconfines
    assert read(client, "commit").unconfines == 1
    read(client, "release")
    assert read(client, "lock").locks == 3
    read(client, "destroy")
finally:
    client.stdin.close()
    assert client.wait(timeout=3) == 0
print("SEVEN_POINTER_OK")
