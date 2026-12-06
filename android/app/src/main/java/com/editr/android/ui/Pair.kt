package com.editr.android.ui

import com.editr.android.data.Computer
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.Keyboard
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.editr.android.net.RemoteError
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import kotlinx.coroutines.launch
import java.util.concurrent.Executors

/** What a pairing QR code holds: where to find the Mac, its key and the one-time code. */
data class PairLink(
    val name: String, val hosts: List<String>, val port: Int, val fingerprint: String, val code: String,
    /** "mac" or "windows"; QR codes from EditR before 0.5.8 leave it out, and they all came from Macs. */
    val platform: String = "mac",
) {
    companion object {
        /** Reads `editr://pair?n=…&h=…&p=…&fp=…&c=…` without Android classes, so tests can run it. */
        fun parse(text: String): PairLink? {
            if (!text.startsWith("editr://pair?")) return null
            val query = text.substringAfter('?').split('&').mapNotNull { part ->
                val key = part.substringBefore('=', "")
                if (key.isEmpty()) null else key to java.net.URLDecoder.decode(part.substringAfter('='), "UTF-8")
            }.toMap()
            val fingerprint = query["fp"]?.lowercase()?.takeIf { it.matches(Regex("[0-9a-f]{64}")) } ?: return null
            val code = query["c"]?.filter(Char::isDigit)?.takeIf { it.length == 8 } ?: return null
            return PairLink(
                name = query["n"] ?: Computer.title,
                platform = query["os"] ?: "mac",
                hosts = query["h"]?.split(',')?.map { it.trim() }?.filter { it.isNotEmpty() } ?: emptyList(),
                port = query["p"]?.toIntOrNull() ?: 47820,
                fingerprint = fingerprint,
                code = code,
            )
        }
    }
}

private enum class Step { Welcome, Scan, Code, Pairing }

@Composable
fun PairScreen(link: PairLink?, done: () -> Unit) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val scope = rememberCoroutineScope()
    var step by remember { mutableStateOf(if (link != null) Step.Pairing else Step.Welcome) }
    var number by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var target by remember { mutableStateOf("") }

    fun start(host: String, hosts: List<String>, port: Int, pin: String?, code: String, name: String) {
        step = Step.Pairing
        number = null
        error = null
        target = name
        scope.launch {
            try {
                model.pair(host, hosts, port, pin, code) { number = it }
                done()
            } catch (e: RemoteError) {
                error = e.message
            } catch (e: Exception) {
                error = e.message ?: "Couldn't pair."
            }
        }
    }

    fun startLink(l: PairLink) {
        // Try each address from the QR code until one answers.
        step = Step.Pairing
        number = null
        error = null
        target = l.name
        Computer.set(l.platform)
        scope.launch {
            var last: String? = null
            val ordered = l.hosts.sortedBy { if (it.endsWith(".local")) 1 else 0 }
            for (host in ordered.ifEmpty { listOf("") }) {
                try {
                    model.pair(host, l.hosts, l.port, l.fingerprint, l.code) { number = it }
                    done()
                    return@launch
                } catch (e: RemoteError) {
                    last = e.message
                    if (e.message?.contains("code", ignoreCase = true) == true) break
                }
            }
            error = last ?: "Couldn't reach your ${Computer.word}."
        }
    }

    DisposableEffect(link) {
        if (link != null) startLink(link)
        onDispose {}
    }

    Column(
        Modifier.fillMaxSize().background(theme.canvas).windowInsetsPadding(WindowInsets.safeDrawing).imePadding()
            .verticalScroll(rememberScrollState()).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Spacer(Modifier.height(24.dp))
        when (step) {
            Step.Welcome -> {
                // EditR's logo, as on the app icon.
                Box(Modifier.size(88.dp).clip(RoundedCornerShape(22.dp)).background(androidx.compose.ui.graphics.Color(0xFF232321)), contentAlignment = Alignment.Center) {
                    Icon(
                        androidx.compose.ui.res.painterResource(com.editr.android.R.drawable.ic_logo), "EditR",
                        tint = androidx.compose.ui.graphics.Color.White, modifier = Modifier.size(64.dp),
                    )
                }
                Spacer(Modifier.height(24.dp))
                T("EditR on your phone", TextKind.LargeTitle)
                Spacer(Modifier.height(12.dp))
                T(
                    "Read your memories, chat with your AIs and answer their permission requests, through EditR on your ${Computer.word}. " +
                        "Your phone talks to your ${Computer.word} directly, with keys only the two of them know.",
                    TextKind.Callout, color = theme.secondaryText,
                )
                Spacer(Modifier.height(28.dp))
                ECard(Modifier.fillMaxWidth()) {
                    T("On your ${Computer.word}", TextKind.Headline)
                    Spacer(Modifier.height(6.dp))
                    T("Open EditR, then Settings › Devices and choose to pair a phone. A QR code and an eight-digit code appear.", TextKind.Callout, color = theme.secondaryText)
                }
                Spacer(Modifier.height(24.dp))
                EButton("Scan the QR code", { step = Step.Scan }, Modifier.fillMaxWidth(), ButtonKind.Primary, Icons.Rounded.QrCodeScanner)
                Spacer(Modifier.height(10.dp))
                EButton("Enter the code instead", { step = Step.Code }, Modifier.fillMaxWidth(), icon = Icons.Rounded.Keyboard)
            }
            Step.Scan -> Scanner(
                found = { text -> PairLink.parse(text)?.let { startLink(it) } },
                cancel = { step = Step.Welcome },
            )
            Step.Code -> CodeEntry(
                start = { host, port, code, name -> start(host, emptyList(), port, null, code, name) },
                cancel = { step = Step.Welcome },
            )
            Step.Pairing -> {
                T(if (error == null) "Pairing with ${target.ifBlank { "your ${Computer.word}" }}" else "Couldn't pair", TextKind.Title)
                Spacer(Modifier.height(20.dp))
                when {
                    error != null -> {
                        T(error ?: "", TextKind.Callout, color = theme.secondaryText)
                        Spacer(Modifier.height(24.dp))
                        EButton("Try again", { step = Step.Welcome; done() }, Modifier.fillMaxWidth(), ButtonKind.Primary)
                    }
                    number == null -> {
                        CircularProgressIndicator(color = theme.primary)
                        Spacer(Modifier.height(16.dp))
                        T("Connecting to your ${Computer.word}…", TextKind.Callout, color = theme.secondaryText)
                    }
                    else -> {
                        T("Check that your ${Computer.word} shows the same number, then choose Pair on your ${Computer.word}.", TextKind.Callout, color = theme.secondaryText)
                        Spacer(Modifier.height(24.dp))
                        Text(
                            number!!.take(3) + " " + number!!.drop(3),
                            style = theme.font(TextKind.LargeTitle).copy(fontFamily = Fonts.mono, fontSize = 44.sp, fontWeight = FontWeight.SemiBold),
                            color = theme.text,
                        )
                        Spacer(Modifier.height(24.dp))
                        T("If the numbers are different, choose Don't Pair on your ${Computer.word}.", TextKind.Footnote, color = theme.secondaryText)
                        Spacer(Modifier.height(16.dp))
                        CircularProgressIndicator(Modifier.size(24.dp), color = theme.primary, strokeWidth = 2.dp)
                    }
                }
            }
        }
    }
}

@Composable
private fun CodeEntry(start: (String, Int, String, String) -> Unit, cancel: () -> Unit) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nearby by model.companion.nearby.collectAsState()
    var host by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    var port by remember { mutableStateOf(47820) }
    var code by remember { mutableStateOf("") }
    DisposableEffect(Unit) {
        model.companion.discover()
        onDispose {}
    }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        T("Enter the code", TextKind.Title)
        T("Choose your ${Computer.word}, then type the eight-digit code from Settings › Devices.", TextKind.Callout, color = theme.secondaryText)
        ESection("Computers on this network") {
            if (nearby.isEmpty()) {
                ERow("Looking for EditR…", "Your ${Computer.word} must be on the same Wi-Fi, with EditR open and pairing open.")
            }
            nearby.forEachIndexed { i, mac ->
                if (i > 0) Divider()
                ERow(mac.name, mac.host, Icons.Rounded.Computer, onClick = { host = mac.host; port = mac.port; name = mac.name; Computer.set(mac.platform) }) {
                    if (host == mac.host) Text("Chosen", style = theme.font(TextKind.Footnote), color = theme.primary)
                }
            }
        }
        EField(host, { host = it.trim(); name = it.trim(); Computer.set("") }, "Or type its address, such as 192.168.1.20")
        EField(code, { code = it.filter(Char::isDigit).take(8) }, "Eight-digit code", number = true, mono = true)
        EButton(
            "Pair", { start(host, port, code, name.ifBlank { host }) }, Modifier.fillMaxWidth(), ButtonKind.Primary,
            enabled = host.isNotBlank() && code.length == 8,
        )
        EButton("Back", cancel, Modifier.fillMaxWidth(), ButtonKind.Plain)
    }
}

@Composable
private fun Scanner(found: (String) -> Unit, cancel: () -> Unit) {
    val context = LocalContext.current
    val theme = LocalTheme.current
    var allowed by remember {
        mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED)
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed = it }
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        T("Scan the QR code", TextKind.Title)
        Spacer(Modifier.height(8.dp))
        T("Point the camera at the code in Settings › Devices on your ${Computer.word}.", TextKind.Callout, color = theme.secondaryText)
        Spacer(Modifier.height(20.dp))
        if (allowed) {
            Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(theme.cardRadius))) { CameraPreview(found) }
        } else {
            ECard(Modifier.fillMaxWidth()) {
                T("EditR needs the camera only to read this code. Nothing is recorded.", TextKind.Callout)
                Spacer(Modifier.height(12.dp))
                EButton("Allow camera", { ask.launch(Manifest.permission.CAMERA) }, kind = ButtonKind.Primary)
            }
        }
        Spacer(Modifier.height(16.dp))
        EButton("Back", cancel, Modifier.fillMaxWidth(), ButtonKind.Plain)
    }
}

@Composable
private fun CameraPreview(found: (String) -> Unit) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    var done by remember { mutableStateOf(false) }
    val executor = remember { Executors.newSingleThreadExecutor() }
    DisposableEffect(Unit) { onDispose { executor.shutdown() } }
    AndroidView(
        factory = { ctx ->
            val view = PreviewView(ctx)
            val future = ProcessCameraProvider.getInstance(ctx)
            future.addListener({
                val provider = future.get()
                val preview = Preview.Builder().build().also { it.surfaceProvider = view.surfaceProvider }
                val reader = QRCodeReader()
                val hints = mapOf(DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE), DecodeHintType.TRY_HARDER to true)
                val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build()
                analysis.setAnalyzer(executor) { image ->
                    try {
                        val plane = image.planes[0]
                        val bytes = ByteArray(plane.buffer.remaining()).also { plane.buffer.get(it) }
                        val source = PlanarYUVLuminanceSource(bytes, plane.rowStride, image.height, 0, 0, image.width, image.height, false)
                        val text = runCatching { reader.decode(BinaryBitmap(HybridBinarizer(source)), hints).text }.getOrNull()
                        if (text != null && !done && text.startsWith("editr://pair")) {
                            done = true
                            ContextCompat.getMainExecutor(context).execute { found(text) }
                        }
                    } finally {
                        image.close()
                    }
                }
                provider.unbindAll()
                provider.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
            }, ContextCompat.getMainExecutor(ctx))
            view
        },
        modifier = Modifier.fillMaxSize(),
    )
}
