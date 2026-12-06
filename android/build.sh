#!/usr/bin/env bash
# Compile NidPie.apk avec les outils du SDK Android (sans Gradle).
# Variables : ANDROID_HOME, VERSION_CODE, VERSION_NAME (facultatives)
#             KS_FILE (clé de signature, par défaut vigie.keystore) et KS_PASS (obligatoire)
set -euo pipefail
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
PLATFORM=$(ls -d "$SDK"/platforms/android-* | grep -E 'android-[0-9]+$' | sort -V | tail -1)
JAR="$PLATFORM/android.jar"
VC="${VERSION_CODE:-1}"; VN="${VERSION_NAME:-dev}"
echo "build-tools : $BT"; echo "plateforme  : $PLATFORM"

rm -rf build && mkdir -p build/gen build/obj build/dex
"$BT/aapt2" compile --dir res -o build/res.zip
"$BT/aapt2" link -I "$JAR" --manifest AndroidManifest.xml --java build/gen \
  --min-sdk-version 26 --target-sdk-version 34 --version-code "$VC" --version-name "$VN" \
  -o build/unsigned.apk build/res.zip
javac --release 8 -encoding UTF-8 -Xlint:-options -classpath "$JAR" \
  -d build/obj $(find src build/gen -name '*.java')
"$BT/d8" --release --min-api 26 --lib "$JAR" --output build/dex $(find build/obj -name '*.class')
(cd build/dex && zip -q ../unsigned.apk classes.dex)
"$BT/zipalign" -f 4 build/unsigned.apk build/aligned.apk
if [ -z "${KS_PASS:-}" ]; then echo "KS_PASS manquant : secret ANDROID_KEYSTORE_PASS absent" >&2; exit 1; fi
KS="${KS_FILE:-vigie.keystore}"
[ -s "$KS" ] || { echo "Clé de signature introuvable ($KS) : le secret ANDROID_KEYSTORE_B64 n'est pas configuré" >&2; exit 1; }
"$BT/apksigner" sign --ks "$KS" --ks-key-alias vigie --ks-pass env:KS_PASS \
  --out build/NidPie.apk build/aligned.apk
"$BT/apksigner" verify build/NidPie.apk
ls -l build/NidPie.apk
