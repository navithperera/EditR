package com.editr.android.net

import com.editr.android.data.Computer
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.math.BigInteger
import java.net.Socket
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.Principal
import java.security.PrivateKey
import java.security.Signature
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import java.util.Date
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.net.ssl.SSLEngine
import javax.net.ssl.X509ExtendedKeyManager
import javax.net.ssl.X509ExtendedTrustManager
import javax.security.auth.x500.X500Principal

/**
 * The phone's keys, all kept in the Android Keystore and never exported:
 * - `editr-tls` proves to the Mac which phone is connecting;
 * - `editr-answer` signs every Allow and Deny, and only the owner's fingerprint, face or screen
 *   lock unlocks it, once per answer;
 * - `editr-cache` encrypts the memories kept for offline reading.
 */
object Keys {
    private const val TLS = "editr-tls"
    private const val ANSWER = "editr-answer"
    private const val CACHE = "editr-cache"

    private fun store(): KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    @Synchronized
    fun ensure() {
        val store = store()
        if (!store.containsAlias(TLS)) generate(TLS, auth = false)
        if (!store.containsAlias(ANSWER)) generate(ANSWER, auth = true)
    }

    private fun generate(alias: String, auth: Boolean) {
        val now = System.currentTimeMillis()
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN or KeyProperties.PURPOSE_VERIFY)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_NONE)
            .setCertificateSubject(X500Principal("CN=EditR phone"))
            .setCertificateSerialNumber(BigInteger.valueOf(now))
            .setCertificateNotBefore(Date(now - 86_400_000L))
            .setCertificateNotAfter(Date(now + 20L * 365 * 86_400_000L))
            .apply {
                if (auth) {
                    setUserAuthenticationRequired(true)
                    setUserAuthenticationParameters(
                        0,
                        KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL,
                    )
                    setInvalidatedByBiometricEnrollment(false)
                }
            }
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore")
            .apply { initialize(spec) }
            .generateKeyPair()
    }

    fun tlsCertificate(): X509Certificate = store().getCertificate(TLS) as X509Certificate
    fun tlsKey(): PrivateKey = store().getKey(TLS, null) as PrivateKey

    /** SHA-256 of this phone's TLS certificate, as the Mac lists it. */
    fun fingerprint(): String = sha256Hex(tlsCertificate().encoded)

    /** The answer key's public half as an uncompressed P-256 point, base64, for pairing. */
    fun answerPublicKey(): String =
        Base64.getEncoder().encodeToString(x963(store().getCertificate(ANSWER).publicKey as ECPublicKey))

    /** A signature ready to unlock with BiometricPrompt. */
    fun answerSignature(): Signature =
        Signature.getInstance("SHA256withECDSA").apply { initSign(store().getKey(ANSWER, null) as PrivateKey) }

    /** Forget every key: the phone must pair again. */
    fun reset() {
        val store = store()
        listOf(TLS, ANSWER, CACHE).forEach { if (store.containsAlias(it)) store.deleteEntry(it) }
    }

    private fun cacheKey(): SecretKey {
        val store = store()
        (store.getKey(CACHE, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(CACHE, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(spec) }
            .generateKey()
    }

    fun seal(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, cacheKey()) }
        return cipher.iv + cipher.doFinal(plain)
    }

    fun open(sealed: ByteArray): ByteArray {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, cacheKey(), GCMParameterSpec(128, sealed, 0, 12))
        return cipher.doFinal(sealed, 12, sealed.size - 12)
    }
}

fun sha256Hex(bytes: ByteArray): String =
    MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

/** An EC public key as 0x04 ‖ X ‖ Y, each coordinate 32 bytes, as Security.framework reads it. */
fun x963(key: ECPublicKey): ByteArray {
    fun fixed(n: BigInteger): ByteArray {
        val b = n.toByteArray()
        return when {
            b.size == 32 -> b
            b.size > 32 -> b.copyOfRange(b.size - 32, b.size)
            else -> ByteArray(32 - b.size) + b
        }
    }
    return byteArrayOf(4) + fixed(key.w.affineX) + fixed(key.w.affineY)
}

/** The number both screens show while pairing; the Mac computes the same one. */
fun pairingNumber(mac: String, phone: String): String {
    val d = MessageDigest.getInstance("SHA-256").digest("editr-pair|$mac|$phone".toByteArray())
    val value = ((d[0].toLong() and 0xff) shl 24) or ((d[1].toLong() and 0xff) shl 16) or
        ((d[2].toLong() and 0xff) shl 8) or (d[3].toLong() and 0xff)
    return "%06d".format(value % 1_000_000)
}

/** Presents the phone's Keystore key and certificate to the Mac. */
class PhoneKeyManager : X509ExtendedKeyManager() {
    override fun chooseClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, socket: Socket?) = "phone"
    override fun chooseEngineClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, engine: SSLEngine?) = "phone"
    override fun getClientAliases(keyType: String?, issuers: Array<out Principal>?) = arrayOf("phone")
    override fun getCertificateChain(alias: String?) = arrayOf(Keys.tlsCertificate())
    override fun getPrivateKey(alias: String?): PrivateKey = Keys.tlsKey()
    override fun getServerAliases(keyType: String?, issuers: Array<out Principal>?): Array<String>? = null
    override fun chooseServerAlias(keyType: String?, issuers: Array<out Principal>?, socket: Socket?): String? = null
}

/**
 * Trusts the Mac only by its pinned key. With no pin yet (pairing by code), it accepts the key
 * it sees and remembers it; the number check on both screens then proves it is the owner's Mac.
 */
class MacTrust(private val pin: String?) : X509ExtendedTrustManager() {
    @Volatile var seen: String? = null
        private set

    private fun check(chain: Array<out X509Certificate>?) {
        val leaf = chain?.firstOrNull() ?: throw CertificateException("The ${Computer.title} sent no key")
        val fp = sha256Hex(leaf.encoded)
        seen = fp
        if (pin != null && fp != pin) throw CertificateException("This isn't the ${Computer.word} you paired with")
    }

    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) = check(chain)
    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?, socket: Socket?) = check(chain)
    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?, engine: SSLEngine?) = check(chain)
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) =
        throw CertificateException("Client side only")
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?, socket: Socket?) =
        throw CertificateException("Client side only")
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?, engine: SSLEngine?) =
        throw CertificateException("Client side only")
    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}
