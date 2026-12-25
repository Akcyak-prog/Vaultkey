package com.local.vaultkey

/**
 * JNI bridge to the Rust vault decryption core (libvaultkey_lib.so).
 * Works directly without starting the WebView or Tauri runtime.
 */
object VaultKeyAutofillBridge {
    init {
        System.loadLibrary("vaultkey_lib")
    }

    @JvmStatic
    external fun unlockAndListEntries(vaultPath: String, masterPassword: String): String
}
