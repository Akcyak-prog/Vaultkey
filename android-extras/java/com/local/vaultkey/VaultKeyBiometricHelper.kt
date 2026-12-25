package com.local.vaultkey

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Hardware-backed Android Keystore helper for optional biometric unlock (v0.9.0 preview).
 *
 * Stores ONLY an AES-256-GCM ciphertext + IV of the master password in private SharedPreferences.
 * The decryption key lives exclusively inside AndroidKeyStore and requires fresh user
 * authentication (fingerprint / face / device credential) before Android releases it.
 *
 * To wire into a UI prompt, add `implementation("androidx.biometric:biometric:1.1.0")`
 * to `src-tauri/gen/android/app/build.gradle.kts` and pass the Cipher from
 * createEncryptCipher() / createDecryptCipher() to BiometricPrompt.CryptoObject.
 */
object VaultKeyBiometricHelper {
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "vaultkey_master_bio_key"
    private const val PREFS_NAME = "vaultkey_bio_prefs"
    private const val PREF_CIPHERTEXT = "enc_master_pw"
    private const val PREF_IV = "enc_master_iv"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"

    private fun getOrCreateKey(): SecretKey {
        val keyStore = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        val existing = keyStore.getKey(KEY_ALIAS, null)
        if (existing is SecretKey) return existing

        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
            .build()

        generator.init(spec)
        return generator.generateKey()
    }

    fun isEnabled(context: Context): Boolean {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return !prefs.getString(PREF_CIPHERTEXT, null).isNullOrEmpty() &&
            !prefs.getString(PREF_IV, null).isNullOrEmpty()
    }

    fun clear(context: Context) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .remove(PREF_CIPHERTEXT)
            .remove(PREF_IV)
            .apply()
    }

    fun createEncryptCipher(): Cipher {
        return Cipher.getInstance(TRANSFORMATION).apply {
            init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        }
    }

    fun saveEncryptedPassword(context: Context, cipher: Cipher, masterPassword: String) {
        val bytes = masterPassword.toByteArray(Charsets.UTF_8)
        val encrypted = cipher.doFinal(bytes)
        bytes.fill(0)
        val iv = cipher.iv

        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(PREF_CIPHERTEXT, Base64.encodeToString(encrypted, Base64.NO_WRAP))
            .putString(PREF_IV, Base64.encodeToString(iv, Base64.NO_WRAP))
            .apply()
    }

    fun createDecryptCipher(context: Context): Cipher? {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val ivB64 = prefs.getString(PREF_IV, null) ?: return null
        val iv = Base64.decode(ivB64, Base64.NO_WRAP)
        return Cipher.getInstance(TRANSFORMATION).apply {
            init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(128, iv))
        }
    }

    fun decryptPassword(context: Context, cipher: Cipher): String? {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val ctB64 = prefs.getString(PREF_CIPHERTEXT, null) ?: return null
        val ct = Base64.decode(ctB64, Base64.NO_WRAP)
        val plain = cipher.doFinal(ct)
        val result = String(plain, Charsets.UTF_8)
        plain.fill(0)
        return result
    }
}
