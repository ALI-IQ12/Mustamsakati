"""Verify resources, alias ownership and the release bundle contents."""
from pathlib import Path
import sys
from xml.etree import ElementTree
from zipfile import ZipFile

android = "{http://schemas.android.com/apk/res/android}"
src = Path("android/app/src/main")
manifest = ElementTree.parse(src / "AndroidManifest.xml")
app = manifest.find("application")
colors = {"blue", "violet", "jade", "coral", "amber", "rose", "cyan", "graphite"}
assert app.get(android + "icon") == "@mipmap/icon_graphite"
assert app.get(android + "roundIcon") == "@mipmap/icon_graphite"
assert {p.stem for p in Path("assets/icons").glob("*")} == colors
assert {p.stem for p in (src / "res/mipmap-anydpi-v26").glob("*")} == {"icon_" + c for c in colors}
assert {p.stem for p in (src / "res/drawable-nodpi").glob("*")} == {"printer_id"}
aliases = app.findall("activity-alias")
assert len(aliases) == len(colors)
for alias in aliases:
    name = alias.get(android + "name").removeprefix(".Printer_")
    assert alias.get(android + "enabled") == str(name == "graphite").lower()
    assert alias.get(android + "icon") == alias.get(android + "roundIcon") == "@mipmap/icon_" + name
    assert alias.get(android + "targetActivity") == ".MainActivity"
    assert alias.find("intent-filter/category").get(android + "name") == "android.intent.category.LAUNCHER"
    spec = ElementTree.parse(src / ("res/mipmap-anydpi-v26/icon_" + name + ".xml"))
    assert spec.find("foreground").get(android + "drawable") == "@drawable/printer_id"
    assert spec.find("background").get(android + "drawable") == "@drawable/tint_" + name
    colors.remove(name)
assert not colors
if len(sys.argv) > 1:
    with ZipFile(sys.argv[1]) as z:
        names = set(z.namelist())
        for alias in aliases:
            name = alias.get(android + "name").removeprefix(".Printer_")
            assert "assets/flutter_assets/assets/icons/" + name + ".png" in names
        assert not any("cards_" in n for n in names)
        assert not any("launcher_" + old in n for n in names for old in ["01","04","05","14","18"])
        for abi in ("arm64-v8a","x86_64"):
            for so in ["libapp", "libflutter"]:
                assert "lib/" + abi + "/" + so + ".so" in names
        assert z.testzip() is None
print("Verified all eight launcher colors, default selection and assets.")
