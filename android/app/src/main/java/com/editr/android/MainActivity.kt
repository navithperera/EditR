package com.editr.android

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.view.WindowManager
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import androidx.biometric.BiometricPrompt
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import com.editr.android.ui.App
import com.editr.android.ui.EditRTheme
import com.editr.android.ui.PairLink
import java.security.Signature

/** Hosts EditR's screens, the app lock and fingerprint or face confirmation for answers. */
class MainActivity : FragmentActivity() {
    private val model get() = (application as EditRApplication).model
    /** A pairing link from a scanned QR code, or a screen a notification asked for. */
    val pairLink = mutableStateOf<PairLink?>(null)
    val openScreen = mutableStateOf<Pair<String, String>?>(null)
    val locked = mutableStateOf(false)
    private var leftAt = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handle(intent)
        // Nothing to protect until a Mac is paired.
        locked.value = model.store.mac.value != null && model.store.settings.value.lock && canAuthenticate()
        // Stay connected in the background, if the owner turned that on before.
        if (model.store.mac.value != null && model.store.settings.value.background) LinkService.sync(this, true)
        setContent {
            val settings by model.store.settings.collectAsState()
            val mac by model.macStyle.collectAsState()
            if (settings.hideScreen) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
            else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            EditRTheme(settings, mac) { App(model, this) }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent?) {
        val data: Uri? = intent?.data
        if (data != null && data.scheme == "editr" && data.host == "pair") pairLink.value = PairLink.parse(data.toString())
        intent?.getStringExtra("screen")?.let { openScreen.value = it to (intent.getStringExtra("id") ?: "") }
    }

    override fun onStart() {
        super.onStart()
        model.foreground = true
        if (model.store.mac.value != null) model.companion.start()
        val away = leftAt > 0 && SystemClock.elapsedRealtime() - leftAt > 60_000
        if (away && model.store.mac.value != null && model.store.settings.value.lock && canAuthenticate()) locked.value = true
    }

    override fun onStop() {
        super.onStop()
        model.foreground = false
        leftAt = SystemClock.elapsedRealtime()
        // Without the background service, the connection closes with the app.
        if (!model.store.settings.value.background && !isChangingConfigurations) model.companion.stop()
    }

    fun canAuthenticate() =
        BiometricManager.from(this).canAuthenticate(BIOMETRIC_STRONG or DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS

    fun unlock() {
        if (!canAuthenticate()) {
            locked.value = false
            return
        }
        prompt("Unlock EditR", null, null, onDone = { locked.value = false }, onFail = {})
    }

    /** Ask for the owner's fingerprint, face or screen lock to unlock [signature] for one answer. */
    fun confirm(title: String, subtitle: String, signature: Signature, onDone: (Signature) -> Unit, onFail: (String) -> Unit) {
        prompt(title, subtitle, signature, onDone = { onDone(it ?: signature) }, onFail = onFail)
    }

    private fun prompt(
        title: String,
        subtitle: String?,
        signature: Signature?,
        onDone: (Signature?) -> Unit,
        onFail: (String) -> Unit,
    ) {
        val callback = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) =
                onDone(result.cryptoObject?.signature)
            override fun onAuthenticationError(errorCode: Int, errString: CharSequence) = onFail(errString.toString())
        }
        val info = BiometricPrompt.PromptInfo.Builder()
            .setTitle(title)
            .apply { if (subtitle != null) setSubtitle(subtitle) }
            .setAllowedAuthenticators(BIOMETRIC_STRONG or DEVICE_CREDENTIAL)
            .build()
        val prompt = BiometricPrompt(this, ContextCompat.getMainExecutor(this), callback)
        if (signature != null) prompt.authenticate(info, BiometricPrompt.CryptoObject(signature)) else prompt.authenticate(info)
    }
}
