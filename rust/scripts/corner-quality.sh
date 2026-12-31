#!/usr/bin/env bash
set -euo pipefail
export CROP_CASES="$RUNNER_TEMP/crop-cases" CARGO_TARGET_DIR="$PWD/target"
mkdir -p "$CROP_CASES"
ref=v4/android/app/src/main/java/iq/mustamsakati/rebuild
javac --release 17 -d "$CROP_CASES" "$ref"/{BoundaryRanker,Geometry,DocumentDetector,BorderLines}.java tests/reference/CropCases.java
(cd "$CROP_CASES" && java iq.mustamsakati.rebuild.CropCases > cases.txt)
FIELD_ASSETS="$CROP_CASES" CHECK_CROP=1 cargo test --locked --release --test corner_quality --test field --test portraits -- --nocapture
files=("$CROP_CASES"/*.baseline)
test "${#files[@]}" -eq 83
echo "Checked ${#files[@]} document and card boundaries"

# Compile the pinned v4 Java detector on the host. Only its Android bitmap
# adapter, health flag and logging are replaced. Use one OpenCV build for both.
python3 - "$ref/LocalVision.java" "$CROP_CASES/LegacyOutlines.java" <<'PY'
import sys
from pathlib import Path
s=Path(sys.argv[1]).read_text()
body=s[s.index('    static List<Geometry.Point[]> outlines'):]
body=body.replace('outlines(Bitmap image)','outlines(byte[] rgb,int w,int h)')
body=body.replace('if(!cv||Math.min(image.getWidth(),image.getHeight())<36)','if(Math.min(w,h)<36)')
body=body.replace('Utils.bitmapToMat(image,src);','''
            src.create(h,w,CvType.CV_8UC4);
            byte[] rgba=new byte[w*h*4];
            for(int i=0;i<w*h;i++){
                System.arraycopy(rgb,i*3,rgba,i*4,3);
                rgba[i*4+3]=(byte)255;
            }
            src.put(0,0,rgba);''')
body=body.replace('passes++;','').replace('Log.w(TAG,"Using line detector",e);','throw e;')
Path(sys.argv[2]).write_text('''package iq.mustamsakati.rebuild;
import java.util.*;
import org.opencv.core.*;
import org.opencv.imgproc.Imgproc;
final class LegacyOutlines {
'''+body)
PY
jar=$(find -L /usr/share/java -name 'opencv*.jar' -print -quit)
test -s "$jar"
g++ -std=c++17 -O2 -fPIC -shared -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" -I/usr/include/opencv4 \
    android/native/outline.cpp -lopencv_imgproc -lopencv_core -o "$CROP_CASES/libpaper_edges.so"
javac --release 17 -cp "$jar:$CROP_CASES" -d "$CROP_CASES" android/src/NativeEdges.java "$CROP_CASES/LegacyOutlines.java" tests/reference/CompareOutlines.java
java -Djava.library.path="$CROP_CASES:/usr/lib/jni" -cp "$jar:$CROP_CASES" iq.mustamsakati.rebuild.CompareOutlines "$CROP_CASES"
