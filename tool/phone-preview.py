"""Use only the built-in examples on the workflow's throwaway emulator."""
import os
import re
import subprocess
import time
from pathlib import Path
from xml.etree import ElementTree

if os.getenv("GITHUB_ACTIONS") != "true" or os.getenv("ANDROID_SERIAL") != "emulator-5554":
    raise SystemExit("Only runs in the release verification workflow")

def adb(*args):
    return subprocess.check_output(["adb", *map(str, args)], timeout=35)

def shell(*args):
    return adb("shell", *args)

def tap(x, y):
    shell("input", "tap", x, y)
    time.sleep(1)

def back():
    shell("input", "keyevent", "BACK")
    time.sleep(1)

def find(label, tries=3):
    for _ in range(tries):
        try:
            shell("uiautomator", "dump", "/sdcard/state.xml")
            xml = ElementTree.fromstring(adb("exec-out", "cat", "/sdcard/state.xml"))
        except (ElementTree.ParseError, subprocess.CalledProcessError,subprocess.TimeoutExpired):
            time.sleep(1)
            continue
        labels = []
        for node in xml.iter("node"):
            if node.get("package") != "iq.mustamsakati.rebuild":
                continue
            text = node.get("content-desc", "") + node.get("text", "")
            if text:
                labels.append(text[:80])
            if label in text:
                a, b, c, d = map(int, re.findall(r"\d+", node.get("bounds")))
                print("Found", label, node.get("bounds"), flush=True)
                return (a+c)//2, (b+d)//2
        print("Waiting for", label, labels[:30], flush=True)
        time.sleep(1)
    raise RuntimeError("Missing control " + label)

def shot(name):
    time.sleep(1.5)
    screen = adb("exec-out", "screencap", "-p")
    if not screen.startswith(b"\x89PNG"):
        raise ValueError("Not a screenshot")
    Path("shots", name+".png").write_bytes(screen)
    print(name, len(screen), flush=True)

Path("shots").mkdir(exist_ok=True)
shell("pm","clear","iq.mustamsakati.rebuild")
shell("wm","size","1080x2690")
shell("wm","density","442")
shell("am","start","-W","-n","iq.mustamsakati.rebuild/.Printer_graphite")
time.sleep(5)
tap(1008,155)
time.sleep(1)
tap(660,2196)
time.sleep(1.5)
tap(530,1740)
back()
shot("00-start")
tap(540,1605)
time.sleep(12)
shot("01-pro")
tap(770,630)
shot("09-types")
back()
tap(265,164)
shot("02-design")
tap(500,2015)
back()
shot("05-night")
tap(265,164)
tap(500,2015)
back()
tap(820,2545)
time.sleep(2)
shot("06-paper")
back()
tap(240,1290)
shot("10-quality")
back()
tap(670,1290)
time.sleep(3)
shot("07-enhance")
tap(225,2550)
shot("08-crop")
back()
time.sleep(1)
tap(265,164)
tap(500,2290)
time.sleep(1)
tap(500,2150)
time.sleep(6)
shot("11-engine")
back()
tap(265,164)
time.sleep(1)
tap(610,1806)
time.sleep(1.5)
shot("04-luxury")
tap(265,164)
time.sleep(1)
tap(610,1330)
time.sleep(1)
shot("03-modern")
tap(265,164)
time.sleep(2)
tap(610,1568)
shot("12-return")
