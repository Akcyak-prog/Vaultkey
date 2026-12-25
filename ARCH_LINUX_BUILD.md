# Building VaultKey on Arch Linux (Desktop & Android, v0.8.0)

This guide covers building **both** the Linux desktop version and the Android `.apk` (with real JNI autofill & Quick Settings Tiles) on **Arch Linux**.

## 1. Install Desktop Dependencies (Tauri v2 + Rust)

```bash
sudo pacman -S --needed \
  base-devel curl wget file openssl appmenu-gtk-module \
  libappindicator-gtk3 librsvg xdotool gtk3 webkit2gtk-4.1 \
  libayatana-appindicator patchelf python

# Install Rust via rustup (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# Install Tauri CLI v2
cargo install tauri-cli --version "^2.0.0" --locked
```

## 2. Test & Build for Linux Desktop

Run from the root `vaultkey/` folder:

```bash
# Run unit tests
cd src-tauri && cargo test && cd ..

# Regenerate all Desktop & Android icons from app-icon.png
cargo tauri icon src-tauri/icons/app-icon.png

# Build Linux release binary + AppImage + deb
cargo tauri build
```

Output locations:
- Binary: `src-tauri/target/release/vaultkey`
- AppImage: `src-tauri/target/release/bundle/appimage/`
- Debian package: `src-tauri/target/release/bundle/deb/`

> Note: On Arch Linux you can also install only `--bundles appimage` if you don't need `.deb`:
> `cargo tauri build --bundles appimage`

## 3. Install Android Build Tools on Arch Linux

Install Java 17 (or 21) and Android SDK command-line tools:

```bash
sudo pacman -S --needed jdk17-openjdk unzip

# Add Android Rust targets
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android

# Create Android SDK directory
mkdir -p "$HOME/Android/Sdk/cmdline-tools"
```

Download **Android Command Line Tools for Linux** from https://developer.android.com/studio#command-line-tools-only, then unpack:

```bash
unzip commandlinetools-linux-*.zip -d "$HOME/Android/Sdk/cmdline-tools"
mv "$HOME/Android/Sdk/cmdline-tools/cmdline-tools" "$HOME/Android/Sdk/cmdline-tools/latest"
```

Add environment variables to `~/.bashrc` (or `~/.zshrc`):

```bash
export JAVA_HOME=/usr/lib/jvm/java-17-openjdk
export ANDROID_HOME="$HOME/Android/Sdk"
export PATH="$PATH:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools"
```

Reload your shell and install SDK + NDK + Build-Tools:

```bash
source ~/.bashrc
yes | sdkmanager --licenses
sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"

# Set NDK_HOME (adjust version if you installed a newer NDK)
export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
echo 'export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"' >> ~/.bashrc
```

## 4. Build & Sign the Android APK (v0.8.0)

Run from the root `vaultkey/` folder:

```bash
# 1. Initialize the Android Gradle project (once)
cargo tauri android init

# 2. Install Quick Settings Tiles, AutofillService, AutofillActivity & JNI bridge
chmod +x android-extras/apply-android-extras.sh
./android-extras/apply-android-extras.sh

# 3. Build slim release APK for modern phones (arm64-v8a)
cargo tauri android build --apk --split-per-abi --target aarch64
```

### Sign the Release APK

Create a keystore **once** outside the Git repository and back it up:

```bash
keytool -genkey -v \
  -keystore "$HOME/vaultkey-release.jks" \
  -keyalg RSA -keysize 2048 -validity 10000 -alias vaultkey
```

Align, sign, and verify:

```bash
BT="$ANDROID_HOME/build-tools/35.0.0"
UNSIGNED="src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release-unsigned.apk"

"$BT/zipalign" -p -f 4 "$UNSIGNED" VaultKey-0.8.0-aligned.apk
"$BT/apksigner" sign \
  --ks "$HOME/vaultkey-release.jks" \
  --ks-key-alias vaultkey \
  --out VaultKey-0.8.0-arm64.apk \
  VaultKey-0.8.0-aligned.apk
"$BT/apksigner" verify --verbose VaultKey-0.8.0-arm64.apk
rm -f VaultKey-0.8.0-aligned.apk
```

## 5. Enable Autofill on Your Phone

1. Install `VaultKey-0.8.0-arm64.apk` and open VaultKey at least once to create or import your `vault.vlt`.
2. Go to **Android Settings → Passwords & accounts → Autofill service → VaultKey Autofill**.
3. If using **Chrome**: open **Chrome → Settings → Autofill services → Autofill using another service**.
4. Tap any login or password field, select **Unlock VaultKey**, enter your master password, and tap an account — Android fills both login and password automatically.
5. For quick access from the shade, edit Quick Settings and add **VaultKey** and **Password Gen**.
