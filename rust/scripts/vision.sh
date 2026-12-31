#!/usr/bin/env bash
set -euo pipefail
# Use the original Android engine sources in the same repository.
cd "$(dirname "$0")/.."
test "${GITHUB_ACTIONS:-}" = true
mkdir -p v4
git -C .. archive HEAD android tool/export_boundary.py | tar -x -C v4
source_dir=v4/android/app/src/main/java/iq/mustamsakati/rebuild
generated=android/generated
mkdir -p "$generated"/{java,assets}
cp "$source_dir"/{Geometry,BorderLines,DocumentDetector,BoundaryRanker,PhotoInsights,ScanProcessing,CaptureLook,PdfPassword,BackupCipher,BackupArchive,PageEdit}.java "$generated/java/"
python3 -m venv "$RUNNER_TEMP/model-env"
"$RUNNER_TEMP/model-env/bin/pip" install --disable-pip-version-check tflite==2.18.0 numpy==2.2.6 flatbuffers==25.2.10 pillow==11.3.0
(cd v4 && "$RUNNER_TEMP/model-env/bin/python" tool/export_boundary.py)
cp v4/android/app/src/main/assets/boundary.tflite "$generated/assets/"
scripts/phone-edges.sh
