set -euo pipefail
cd tool/orion
t="$ANDROID_HOME/build-tools/36.0.0"
j="$ANDROID_HOME/platforms/android-35/android.jar"
out=$(mktemp -d)
mkdir "$out/classes" "$out/dex"
javac -source 17 -target 17 -cp "$j" -d "$out/classes" *.java
jar cf "$out/classes.jar" -C "$out/classes" .
"$t/d8" --min-api 32 --lib "$j" --output "$out/dex" "$out/classes.jar"
"$t/aapt2" link -o "$out/empty.apk" -I "$j" --manifest AndroidManifest.xml --min-sdk-version 32 --target-sdk-version 35
mkdir -p assets; cp app.json assets/app.json; zip -qj "$out/empty.apk" "$out/dex/classes.dex"; zip -q "$out/empty.apk" assets/app.json
"$t/zipalign" -f 4 "$out/empty.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/test.p12" -storepass android -alias driver -dname "CN=Android Test" -keyalg RSA -validity 2
"$t/apksigner" sign --ks "$out/test.p12" --ks-pass pass:android --out "$RUNNER_TEMP/driver.apk" "$out/aligned.apk"
