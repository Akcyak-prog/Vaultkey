# Copies VaultKey Android Quick Settings Tiles & AutofillService into src-tauri/gen/android
# and registers the services in AndroidManifest.xml (idempotent).
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$MainDir = Join-Path $Root "src-tauri\gen\android\app\src\main"
$Manifest = Join-Path $MainDir "AndroidManifest.xml"

if (-not (Test-Path $MainDir)) {
    throw "Android project not found at $MainDir. Run 'cargo tauri android init' first."
}

$JavaSrc = Join-Path $PSScriptRoot "java\com\local\vaultkey"
$JavaDst = Join-Path $MainDir "java\com\local\vaultkey"
New-Item -ItemType Directory -Force -Path $JavaDst | Out-Null
Copy-Item -Force -Path (Join-Path $JavaSrc "*.kt") -Destination $JavaDst

$ResSrc = Join-Path $PSScriptRoot "res"
$ResDst = Join-Path $MainDir "res"
foreach ($sub in @("xml", "drawable", "values")) {
    $d = Join-Path $ResDst $sub
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    Copy-Item -Force -Path (Join-Path $ResSrc "$sub\*") -Destination $d
}

$XmlText = Get-Content -Raw -Encoding UTF8 $Manifest
if ($XmlText -notmatch "VaultKeyAutofillActivity") {
    $Block = @"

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
"@
    $Updated = $XmlText -replace "</application>", "$Block`r`n    </application>"
    Set-Content -Path $Manifest -Value $Updated -Encoding UTF8
    Write-Host "Registered VaultKey tiles and AutofillService in AndroidManifest.xml"
} else {
    Write-Host "AndroidManifest.xml already contains VaultKey services (skipped)."
}

Write-Host "Done! Android extras applied successfully."
