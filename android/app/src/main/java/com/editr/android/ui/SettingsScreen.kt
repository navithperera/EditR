package com.editr.android.ui

import com.editr.android.data.Computer
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material.icons.rounded.RemoveCircleOutline
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.LinkOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.editr.android.LinkService
import com.editr.android.data.Settings
import com.editr.android.net.Link

@Composable
fun SettingsScreen() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val insets = LocalInsets.current
    val context = LocalContext.current
    val activity = LocalActivity.current
    val settings by model.store.settings.collectAsState()
    val mac by model.macStyle.collectAsState()
    val device by model.device.collectAsState()
    val link by model.link.collectAsState()
    val macName by model.macName.collectAsState()
    val saved by model.saved.collectAsState()
    val nav = LocalNav.current
    LaunchedEffect(link) { if (link == Link.Online && device.chat != "off") runCatching { model.refreshChats() } }
    var forgetting by remember { mutableStateOf(false) }
    var pendingNotify by remember { mutableStateOf<((Settings) -> Settings)?>(null) }

    fun update(change: (Settings) -> Settings) {
        model.store.update(change)
        val s = model.store.settings.value
        LinkService.sync(context, s.background)
    }
    val askNotifications = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        val change = pendingNotify
        pendingNotify = null
        if (granted && change != null) update(change)
        if (!granted) model.notice("Notifications are off for EditR in Android's settings.")
    }
    /** Turning on a notification also keeps EditR connected, or nothing could arrive. */
    fun notify(change: (Settings) -> Settings, on: Boolean) {
        val withLink: (Settings) -> Settings = { s -> change(s).let { if (on) it.copy(background = true) else it } }
        val granted = Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (on && !granted) {
            pendingNotify = withLink
            askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            update(withLink)
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(insets.padding(12)),
        verticalArrangement = Arrangement.spacedBy(22.dp),
    ) {
        ESection("Design", "Match my ${Computer.title} uses the style you chose in EditR on your ${Computer.word} (now ${mac.style.replaceFirstChar { it.uppercase() }}).") {
            EChoice(
                listOf(
                    Triple("mac", "Match my ${Computer.title}", null),
                    Triple("native", Style.Native.title, Style.Native.summary),
                    Triple("folio", Style.Folio.title, Style.Folio.summary),
                    Triple("bloom", Style.Bloom.title, Style.Bloom.summary),
                    Triple("retro", Style.Retro.title, Style.Retro.summary),
                ),
                settings.design,
            ) { v -> update { it.copy(design = v) } }
        }
        ESection("Appearance") {
            EChoice(
                listOf(
                    Triple("mac", "Match my ${Computer.title}", null), Triple("System", "System", "Follows this phone's dark theme"),
                    Triple("Daylight", "Daylight", null), Triple("Midnight", "Midnight", null),
                ),
                settings.appearance,
            ) { v -> update { it.copy(appearance = v) } }
        }
        ESection("Home") {
            EChoice(
                listOf(Triple(true, "Tiles", "Counts in a grid of cards"), Triple(false, "List", "One row for each kind of memory")),
                settings.homeTiles,
            ) { v -> update { it.copy(homeTiles = v) } }
        }
        ESection(footer = "Easy reach gives Home, Atlas and Chat a tall header, so what you tap sits lower on the screen, and puts Atlas's search and views above the bottom bar. Reduce transparency draws Native's glass as solid frosted panels. Increase contrast makes secondary text and rules as strong as body text. Wallpaper colours are for Bloom on Android 12 and later.") {
            EToggle("Easy reach", "The controls you use most, near your thumb", settings.easyReach) { on -> update { it.copy(easyReach = on) } }
            Divider()
            EToggle("Wallpaper colours in Bloom", null, settings.wallpaperColors) { on -> update { it.copy(wallpaperColors = on) } }
            Divider()
            EToggle("Reduce transparency", null, settings.reduceTransparency) { on -> update { it.copy(reduceTransparency = on) } }
            Divider()
            EToggle("Increase contrast", null, settings.increaseContrast) { on -> update { it.copy(increaseContrast = on) } }
        }
        ESection("Atlas", "Natural turning moves the globe with your finger, as if you were spinning it. Momentum keeps it turning after a flick.") {
            EChoice(
                listOf(Triple(false, "Follows your finger", "Natural"), Triple(true, "Moves the other way", "Like scrolling a page")),
                settings.orbitReversed,
            ) { v -> update { it.copy(orbitReversed = v) } }
        }
        ESection("Orbit momentum") {
            EChoice(
                listOf(Triple("off", "Off", null), Triple("light", "Light", null), Triple("medium", "Medium", null), Triple("heavy", "Heavy", null)),
                settings.momentum,
            ) { v -> update { it.copy(momentum = v) } }
        }
        ESection(
            "Notifications",
            "Each kind is off until you turn it on. Notifications need EditR to stay connected in the background, which shows a small ongoing notification. Lock screens show only who is asking, never the command or the memory.",
        ) {
            EToggle("AI permission requests", "When Claude Code, Codex or Antigravity asks", settings.notifyRequests) { on -> notify({ it.copy(notifyRequests = on) }, on) }
            Divider()
            EToggle("Chat messages", "New messages from AIs in your chats", settings.notifyChat) { on -> notify({ it.copy(notifyChat = on) }, on) }
            Divider()
            EToggle("Changes to review", "When a change waits in the Review Queue", settings.notifyReview) { on -> notify({ it.copy(notifyReview = on) }, on) }
            Divider()
            EToggle("Stay connected in the background", null, settings.background) { on -> update { it.copy(background = on) } }
        }
        if (device.chat != "off") {
            val goLive = saved.filter { it.isGoLive }.sortedByDescending { it.updated }
            ESection("Go Live history", "Hands-free sessions are saved here, as on your ${Computer.word}, instead of in the chat list.") {
                if (goLive.isEmpty()) {
                    T(
                        if (link == Link.Online) "Sessions you start with Go Live show here." else "Connect to your ${Computer.word} to see them.",
                        TextKind.Footnote, Modifier.padding(16.dp), color = theme.secondaryText,
                    )
                }
                goLive.forEachIndexed { i, s ->
                    if (i > 0) Divider()
                    ERow(s.title, s.updated.take(10), onClick = { nav.go(Screen.Saved(s.id)) }) {
                        Icon(Icons.Rounded.ChevronRight, null, tint = theme.secondaryText)
                    }
                }
            }
        }
        ESection("Privacy") {
            EToggle(
                "Lock EditR", if (activity.canAuthenticate()) "Fingerprint, face or screen lock after a minute away" else "Set up a screen lock on this phone first",
                settings.lock && activity.canAuthenticate(),
            ) { on -> update { it.copy(lock = on) } }
            Divider()
            EToggle("Hide from screenshots and recent apps", null, settings.hideScreen) { on -> update { it.copy(hideScreen = on) } }
            Divider()
            EToggle("Keep a copy for offline reading", "Encrypted with a key that stays in this phone", settings.offline) { on -> update { it.copy(offline = on) } }
        }
        ESection(
            "Your ${Computer.word}",
            "What this phone may do is set on your ${Computer.word}, in Settings › Devices.",
        ) {
            ERow(macName.ifBlank { Computer.title }, if (link == Link.Online) "Connected" else "Not connected")
            Divider()
            ERow(
                "Memory changes",
                when (device.changes) { "read" -> "Read only"; "full" -> "Full access, no review"; else -> "Suggest, for your review" },
            )
            Divider()
            ERow("Can see", when (device.level) { "normal" -> "Normal memories"; "private" -> "Everything, including private"; else -> "Normal and personal memories" })
            Divider()
            ERow("Chats", when (device.chat) { "off" -> "Off"; "read" -> "Read"; else -> "Read and post" })
            Divider()
            ERow("AI permission requests", when (device.requests) { "off" -> "Off"; "see" -> "See them"; else -> "See and answer" })
            Divider()
            ERow("Approve changes from this phone", if (device.approve) "On" else "Off")
        }
        AddressSection()
        EButton("Forget This ${Computer.title}…", { forgetting = true }, Modifier.fillMaxWidth(), ButtonKind.Danger, Icons.Rounded.LinkOff)
        T(
            "EditR for Android ${com.editr.android.BuildConfigVersion.name(androidx.compose.ui.platform.LocalContext.current)} · Newsreader, Plus Jakarta Sans and JetBrains Mono are under the SIL Open Font License.",
            TextKind.Caption, color = theme.secondaryText,
        )
    }
    if (forgetting) {
        AlertDialog(
            onDismissRequest = { forgetting = false },
            title = { Text("Forget ${macName.ifBlank { "this ${Computer.word}" }}?", style = theme.font(TextKind.Title3)) },
            text = {
                Text(
                    "This phone deletes its keys and the memories it kept for offline reading. To connect again, pair it anew. Remove it on your ${Computer.word} too, in Settings › Devices.",
                    style = theme.font(TextKind.Callout),
                )
            },
            confirmButton = { EButton("Forget", { forgetting = false; LinkService.sync(context, false); model.forget() }, kind = ButtonKind.Danger) },
            dismissButton = { EButton("Cancel", { forgetting = false }, kind = ButtonKind.Plain) },
            containerColor = theme.surfaceHigh,
        )
    }
}

/** Whether an address only works on your home network, or from anywhere (Tailscale or a VPN). */
fun addressKind(host: String): String {
    val parts = host.split('.').mapNotNull { it.toIntOrNull() }
    return when {
        host.endsWith(".ts.net") -> "Tailscale name, works anywhere"
        parts.size == 4 && parts[0] == 100 && parts[1] in 64..127 -> "Tailscale, works anywhere"
        host.endsWith(".local") -> "Same Wi-Fi"
        parts.size == 4 && (parts[0] == 10 || (parts[0] == 192 && parts[1] == 168) || (parts[0] == 172 && parts[1] in 16..31)) -> "Same Wi-Fi, or a VPN"
        else -> "Another network"
    }
}

/** The addresses the phone tries for the Mac, and a field to add one, such as its Tailscale name. */
@Composable
private fun AddressSection() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val mac by model.store.mac.collectAsState()
    var adding by remember { mutableStateOf("") }
    val paired = mac ?: return
    val anywhere = (paired.hosts + paired.extra).any { addressKind(it).contains("anywhere") }
    ESection(
        "Reaching your ${Computer.word}",
        if (anywhere) "Your phone can reach your ${Computer.word} from anywhere while Tailscale is on, on both."
        else "Your phone reaches your ${Computer.word} on the same Wi-Fi. To connect from anywhere, install Tailscale on your ${Computer.word} and this phone and sign in to both; your phone learns the new address the next time it connects at home, or type it below.",
    ) {
        paired.hosts.forEachIndexed { i, host ->
            if (i > 0) Divider()
            ERow(host, addressKind(host) + " · from your ${Computer.word}")
        }
        paired.extra.forEach { host ->
            Divider()
            ERow(host, addressKind(host) + " · added here") {
                IconButton(androidx.compose.material.icons.Icons.Rounded.RemoveCircleOutline, "Remove $host", theme.danger) {
                    model.setExtraAddresses(paired.extra - host)
                }
            }
        }
        Divider()
        Row(Modifier.padding(12.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            EField(adding, { adding = it.trim() }, "Add an address, such as mac.tail1234.ts.net", Modifier.weight(1f))
            androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp))
            EButton("Add", {
                model.setExtraAddresses(paired.extra + adding)
                model.notice("Added. EditR tries every address at once.")
                adding = ""
            }, kind = ButtonKind.Primary, enabled = adding.isNotBlank())
        }
    }
}
