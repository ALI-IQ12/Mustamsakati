"""Structurally validate the ARM64 release payload."""
import io, os, pathlib, re, subprocess, sys, tempfile, zipfile
from PIL import Image
from xml.etree import ElementTree
root=pathlib.Path('v4/android/app/src/main/res')
app=pathlib.Path('android/res')
for item in ['drawable/tint_graphite.xml','drawable-nodpi/printer_id.png','mipmap-anydpi-v26/icon_graphite.xml']:
    assert (root/item).read_bytes()==(app/item).read_bytes(),item
apk=pathlib.Path(sys.argv[1])
with zipfile.ZipFile(apk) as z:
    items=z.namelist()
    libs={n for n in items if n.endswith('.so')}
    assert libs=={'lib/arm64-v8a/'+name for name in ['libpaper_edges.so','libmustamsakati.so','libtensorflowlite_jni.so']},libs
    for n in sorted(libs):
        binary=z.read(n)
        assert binary[:5]==b'\x7fELF\x02' and int.from_bytes(binary[18:20],'little')==183,n
        # Removing the full OpenCV AAR also removes its shared C++ runtime.
        # Ensure none of our three ELF binaries depend on that or another absent library.
        with tempfile.NamedTemporaryFile() as so:
            so.write(binary)
            so.flush()
            table=subprocess.check_output(["readelf","-d",so.name],text=True)
        needed=set(re.findall(r"\(NEEDED\).*?\[([^]]+)\]",table))
        system={"libc.so","libandroid.so","libdl.so","liblog.so","libm.so","libz.so"}
        assert needed and needed <= system,(n,needed)
        print(n,"dependencies",sorted(needed))
        print(n,'uncompressed',len(binary),'packed',z.getinfo(n).compress_size)
    assert b'Java_iq_mustamsakati_rebuild_NativeEdges_coordinates' in z.read('lib/arm64-v8a/libpaper_edges.so')
    assert b'CheckVision' not in z.read('lib/arm64-v8a/libmustamsakati.so')
    assert z.read('assets/boundary.tflite')[4:8]==b'TFL3'
    assert not any('cases.txt' in n or n.endswith(('.baseline','.rgb','.a')) for n in items)
    dex=b''.join(z.read(n) for n in items if n.endswith('.dex'))
    for entry in [b'PaperView;',b'PaperView$Layer;',b'setTranslationX',b'setTranslationY',b'PaperMotion;',b'CropImage;',b'bindThumbnail',b'NativeEdges;',b'VisionBridge;',b'coordinates',b'paper_edges',b'org/tensorflow/lite/Interpreter;',b'PdfOptions;',b'paperstable/Host;']:
        assert entry in dex,entry
    assert b'robolectric' not in dex and b'CanvasTest;' not in dex
    assert b'org/opencv/' not in dex and b'CheckVision;' not in dex
    # AGP shortens the file paths inside release APKs, so check resource
    # names via the compiled table and locate the PNG by its visible pixels.
    manifest=ElementTree.parse('android/AndroidManifest.xml').find('application')
    for attr in ('icon','roundIcon'):
        assert manifest.get('{http://schemas.android.com/apk/res/android}'+attr)=='@mipmap/icon_graphite'
    bt=os.getenv('ANDROID_BUILD_TOOLS') or os.environ['ANDROID_HOME']+'/build-tools/35.0.0'
    resources=subprocess.check_output([bt+'/aapt2','dump','resources',str(apk)],text=True)
    for res in ('mipmap/icon_graphite','drawable/tint_graphite','drawable/printer_id'):
        assert res in resources,res
    original=Image.open(root/'drawable-nodpi/printer_id.png').convert('RGBA')
    for name in items:
        if not name.startswith('res/') or not name.endswith('.png'):
            continue
        with Image.open(io.BytesIO(z.read(name))) as icon:
            if icon.size!=original.size:
                continue
            actual=icon.convert('RGBA')
            if actual.convert('RGBa').tobytes()==original.convert('RGBa').tobytes():
                print('v4 graphite adaptive icon verified, visible pixels exact:',name,icon.size)
                break
    else:
        raise AssertionError('No matching v4 icon artwork found in APK')
size=apk.stat().st_size
print('APK bytes',size,'saved vs 0.9',round(100*(1-size/47201571),2),'%')
assert size<18402944
