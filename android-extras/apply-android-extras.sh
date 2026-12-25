#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
MAIN_DIR="$ROOT/src-tauri/gen/android/app/src/main"
MANIFEST="$MAIN_DIR/AndroidManifest.xml"

if [[ ! -d "$MAIN_DIR" ]]; then
  echo "ERROR: Android project not found at $MAIN_DIR. Run 'cargo tauri android init' first." >&2
  exit 1
fi

mkdir -p "$MAIN_DIR/java/com/local/vaultkey"
cp -f "$SCRIPT_DIR/java/com/local/vaultkey/"*.kt "$MAIN_DIR/java/com/local/vaultkey/"

for sub in xml drawable values; do
  mkdir -p "$MAIN_DIR/res/$sub"
  cp -f "$SCRIPT_DIR/res/$sub/"* "$MAIN_DIR/res/$sub/"
done

python3 - "$MANIFEST" << 'PY'
import sys
from pathlib import Path

manifest = Path(sys.argv[1])
text = manifest.read_text(encoding="utf-8")

if "VaultKeyAutofillActivity" in text:
    print("AndroidManifest.xml already contains VaultKey v0.8.0 services (skipped).")
    sys.exit(0)

# Remove older v0.7.0 block if present to avoid duplicate service entries
start_marker = "<!-- VaultKey Quick Settings Tiles & AutofillService -->"
if start_marker in text:
    before, rest = text.split(start_marker, 1)
    idx = rest.find("</application>")
    if idx != -1:
        text = before.rstrip() + "\n    " + rest[idx:]

block = """
        <!-- VaultKey Quick Settings Tiles & AutofillService -->
        <activity
            android:name=".VaultKeyAutofillActivity"
            android:exported="false"
            android:excludeFromRecents="true"
            android:theme="@android:style/Theme.DeviceDefault.NoActionBar" />

        <service
            android:name=".VaultKeyTileService"
            android:exported="true"
            android:icon="@drawable/ic_vaultkey_tile"
            android:label="@string/vaultkey_tile_label"
            android:permission="android.permission.BIND_QUICK_SETTINGS_TILE">
            <intent-filter>
                <action android:name="android.service.quicksettings.action.QS_TILE" />
            </intent-filter>
        </service>

        <service
            android:name=".VaultKeyGeneratorTileService"
            android:exported="true"
            android:icon="@drawable/ic_vaultkey_tile"
            android:label="@string/vaultkey_gen_tile_label"
            android:permission="android.permission.BIND_QUICK_SETTINGS_TILE">
            <intent-filter>
                <action android:name="android.service.quicksettings.action.QS_TILE" />
            </intent-filter>
        </service>

        <service
            android:name=".VaultKeyAutofillService"
            android:exported="true"
            android:label="@string/vaultkey_autofill_label"
            android:permission="android.permission.BIND_AUTOFILL_SERVICE">
            <intent-filter>
                <action android:name="android.service.autofill.AutofillService" />
            </intent-filter>
            <meta-data
                android:name="android.autofill"
                android:resource="@xml/vaultkey_autofill_service" />
        </service>
"""

if "</application>" not in text:
    raise SystemExit("ERROR: </application> tag not found in AndroidManifest.xml")

text = text.replace("</application>", f"{block}\n    </application>", 1)
manifest.write_text(text, encoding="utf-8")
print("Registered VaultKey tiles, AutofillService, and AutofillActivity in AndroidManifest.xml")
PY

echo "Done! Android extras v0.8.0 applied successfully."
