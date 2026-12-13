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
        except (ElementTree.ParseError, subprocess.CalledProcessError):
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

shell("am", "start", "-W", "-n", "iq.mustamsakati.rebuild/.Printer_graphite")
time.sleep(5)
tap(1006, 140)
tap(*find("الحماية والنسخ الاحتياطي"))
tap(*find("منع تصوير الشاشة"))
back()
shot("01-start")
tap(*find("تجربة النماذج"))
time.sleep(9)
shot("02-cards")
tap(*find("المظهر"))
shot("03-light")
tap(*find("إعداد الورق"))
shot("04-layout")
back()
tap(*find("معاينة"))
time.sleep(3)
shot("05-preview")
back()
tap(*find("البطاقة الوطنية"))
time.sleep(2)
shot("06-enhance")
tap(*find("ضبط الحواف"))
time.sleep(4)
find("قص ومعالجة")
shot("07-crop")
