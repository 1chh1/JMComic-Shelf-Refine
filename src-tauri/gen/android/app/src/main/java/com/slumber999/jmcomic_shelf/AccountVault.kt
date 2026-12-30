package com.slumber999.jmcomic_shelf

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import androidx.annotation.Keep
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@Keep
object AccountVault {

    // Called only from Rust. Never expose session material through a WebView bridge.
    @JvmStatic
    @Synchronized
    fun access(context: Context, input: ByteArray): ByteArray {
        return crypt(context, input, "sessions.v1")
    }

    @JvmStatic
    @Synchronized
    fun aiAccess(context: Context, input: ByteArray): ByteArray =
        crypt(context, input, "models.v1")

    @JvmStatic
    @Synchronized
    fun resetSessions(context: Context, input: ByteArray): ByteArray =
        reset(context, input, "sessions.v1")

    @JvmStatic
    @Synchronized
    fun resetModels(context: Context, input: ByteArray): ByteArray =
        reset(context, input, "models.v1")

    private fun reset(context: Context, input: ByteArray, name: String): ByteArray {
        require(input.isEmpty())
        val alias = "refine.$name"
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        // Never open the old ciphertext. Remove recovery copies before the base file.
        for (suffix in listOf(".bak", ".new", "")) {
            val file = File(context.noBackupFilesDir, name + suffix)
            check(file.delete() || !file.exists())
        }
        if (store.containsAlias(alias)) store.deleteEntry(alias)
        check(!store.containsAlias(alias))
        return byteArrayOf()
    }

    private fun crypt(context: Context, input: ByteArray, name: String): ByteArray {
        val alias = "refine.$name"
        val file = AtomicFile(File(context.noBackupFilesDir, name))
        val stored = try { file.readFully() } catch (e: java.io.FileNotFoundException) {
            if (file.baseFile.exists()) throw e
            null
        }
        if (input.isEmpty() && stored == null) return byteArrayOf()
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val key = store.getKey(alias, null) as? SecretKey ?: run {
            check(stored == null)
            KeyGenerator.getInstance("AES", "AndroidKeyStore").run {
                init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256).build())
                generateKey()
            }
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        if (input.isEmpty()) {
            val bytes = requireNotNull(stored)
            require(bytes.size >= 28)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, bytes, 0, 12))
            return cipher.doFinal(bytes, 12, bytes.size - 12)
        }
        cipher.init(Cipher.ENCRYPT_MODE, key)
        check(cipher.iv.size == 12)
        val bytes = cipher.iv + cipher.doFinal(input)
        val stream = file.startWrite()
        try {
            stream.write(bytes)
            file.finishWrite(stream)
        } catch (e: Exception) {
            file.failWrite(stream)
            throw e
        }
        check(file.readFully().contentEquals(bytes))
        return byteArrayOf()
    }
}
