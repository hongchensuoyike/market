package dev.market

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The R2 token's seal on Android, where Rune has no credential store: an AES-256-GCM key that
 * lives in the Android Keystore and never leaves it does the encrypting, and the ciphertext sits
 * in the app's own private sandbox (`files/market/r2.secret`, written by `src/secret/android.rs`).
 *
 * [seal] returns a fresh twelve-byte IV followed by the ciphertext and its tag; [open] reverses
 * it. The key is generated on first use, survives app updates, and is dropped by [erase] (or by
 * the system when the app is uninstalled). A locked or reset Keystore makes [open] return null,
 * which `src/sync` reads as "no token saved": the settings form comes back instead of a request
 * signed with nonsense.
 *
 * Rust calls these over JNI with the method ids bound in `JNI_OnLoad`, so every name and
 * signature here is part of the contract in `src/secret/android.rs`.
 */
object MarketSecrets {
    private const val KEYSTORE = "AndroidKeyStore"
    private const val PREFIX = "market.secret."
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128

    @JvmStatic
    fun seal(name: String, plain: String): ByteArray? = try {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key(PREFIX + name))
        val iv = cipher.iv
        iv + cipher.doFinal(plain.toByteArray(Charsets.UTF_8))
    } catch (e: Exception) {
        null
    }

    @JvmStatic
    fun open(name: String, sealed: ByteArray): String? = try {
        if (sealed.size <= IV_BYTES) {
            null
        } else {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(
                Cipher.DECRYPT_MODE,
                key(PREFIX + name),
                GCMParameterSpec(TAG_BITS, sealed, 0, IV_BYTES),
            )
            String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES), Charsets.UTF_8)
        }
    } catch (e: Exception) {
        null
    }

    @JvmStatic
    fun erase(name: String) {
        try {
            KeyStore.getInstance(KEYSTORE).apply { load(null) }.deleteEntry(PREFIX + name)
        } catch (e: Exception) {
            // No key to drop, or no Keystore to drop it from: Rust removes the file either way.
        }
    }

    /** The app's one key, generated the first time it is needed and never exported. */
    private fun key(alias: String): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (store.getEntry(alias, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                alias,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }
}
