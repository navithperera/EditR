package com.editr.android.ui

import com.editr.android.data.Computer
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.CloudOff
import androidx.compose.material.icons.rounded.Inbox
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.editr.android.net.Link
import java.time.LocalTime

private val kindNames = listOf(
    "profile" to "Profile",
    "project" to "Projects",
    "knowledge" to "Knowledge",
    "journal" to "Journal",
)

@Composable
fun HomeScreen() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val insets = LocalInsets.current
    val home by model.home.collectAsState()
    val link by model.link.collectAsState()
    val requests by model.requests.collectAsState()
    val proposals by model.proposals.collectAsState()
    val chats by model.chats.collectAsState()
    val device by model.device.collectAsState()
    val problem by model.companion.problem.collectAsState()
    val macName by model.macName.collectAsState()
    val settings by model.store.settings.collectAsState()
    val hour = LocalTime.now().hour
    val greeting = when (hour) {
        in 5..11 -> "Good morning"
        in 12..17 -> "Good afternoon"
        else -> "Good evening"
    }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.padding(16), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                T(greeting, TextKind.LargeTitle)
                T(
                    if (home.vault.isNotBlank()) "${home.vault} · on ${macName.ifBlank { "your ${Computer.word}" }}" else "EditR on ${macName.ifBlank { "your ${Computer.word}" }}",
                    TextKind.Callout, color = theme.secondaryText,
                )
            }
            // Retro's kingfisher greets you, as on the Mac's Home.
            if (theme.style == Style.Retro) PixelReader(2.dp)
            }
        }
        if (link != Link.Online) {
            item {
                ECard(Modifier.fillMaxWidth(), border = theme.hairline) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.CloudOff, null, tint = theme.secondaryText)
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            T(if (link == Link.Connecting) "Connecting to your ${Computer.word}…" else "Offline", TextKind.Headline)
                            T(
                                problem ?: "Showing the copy saved on this phone. EditR connects when your ${Computer.word} is on the same network with EditR open.",
                                TextKind.Footnote, color = theme.secondaryText,
                            )
                        }
                    }
                }
            }
        }
        val waiting = requests.filter { !it.dismissed }
        if (waiting.isNotEmpty() && device.requests != "off") {
            item {
                ECard(Modifier.fillMaxWidth(), accented = true, onClick = { nav.go(Screen.Requests) }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Shield, null, tint = theme.primary)
                        Spacer(Modifier.width(12.dp))
                        Column(Modifier.weight(1f)) {
                            T("Waiting on you", TextKind.Headline, color = theme.onPrimaryContainer)
                            T(
                                waiting.joinToString { it.appName }.let { "$it ${if (waiting.size == 1) "is" else "are"} asking for permission" },
                                TextKind.Footnote, color = theme.onPrimaryContainer,
                            )
                        }
                        Badge(waiting.size)
                    }
                }
            }
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                StatCard(
                    "Review", if (device.approve) "${home.proposals}" else "${proposals.size}",
                    if (device.approve) "changes wait" else "of yours wait", Icons.Rounded.Inbox, Modifier.weight(1f),
                ) { nav.go(Screen.Review) }
                StatCard("Chats", "${chats.size}", if (chats.any { it.live }) "open, live" else "open", null, Modifier.weight(1f)) {
                    nav.place(Screen.Chat)
                }
            }
        }
        item {
            Row(Modifier.padding(top = 6.dp, start = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                if (theme.style == Style.Retro) {
                    PixelSpectrumBar(Modifier.width(24.dp).height(10.dp))
                    Spacer(Modifier.width(8.dp))
                }
                Eyebrow("Memories")
            }
        }
        // Tiles or a list, as chosen in Settings, like Home on the Mac.
        if (!settings.homeTiles) {
            item {
                ESection {
                    kindNames.forEachIndexed { i, (type, label) ->
                        if (i > 0) Divider()
                        ERow(label, onClick = { AtlasFilter.type = type; nav.place(Screen.Atlas) }) {
                            Box(Modifier.size(10.dp).clip(CircleShape).background(theme.kind(type)))
                            Spacer(Modifier.width(12.dp))
                            val count = home.counts[type] ?: 0
                            if (theme.style == Style.Retro) T("[$count]", style = theme.mono, color = theme.secondaryText)
                            else T("$count", TextKind.Body, color = theme.secondaryText)
                        }
                    }
                }
            }
        } else items(kindNames.chunked(2)) { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                pair.forEach { (type, label) ->
                    ECard(Modifier.weight(1f), onClick = { AtlasFilter.type = type; nav.place(Screen.Atlas) }) {
                        Box(Modifier.size(10.dp).clip(CircleShape).background(theme.kind(type)))
                        Spacer(Modifier.height(10.dp))
                        T("${home.counts[type] ?: 0}", TextKind.Title, style = theme.font(TextKind.Title, FontWeight.Bold))
                        T(label, TextKind.Subheadline, color = theme.secondaryText)
                    }
                }
            }
        }
        if (device.canWrite) {
            item {
                EButton(
                    "Add a Memory", { nav.go(Screen.Add()) }, Modifier.fillMaxWidth().padding(top = 6.dp), ButtonKind.Primary, Icons.Rounded.Add,
                    enabled = link == Link.Online,
                )
            }
        }
        item {
            T(
                when (device.changes) {
                    "full" -> "This phone has full access: what you add or edit here is saved at once."
                    "read" -> "This phone can read your memories. Change what it may do on your ${Computer.word} in Settings › Devices."
                    else -> "What you add or edit here waits for your approval on your ${Computer.word}."
                },
                TextKind.Footnote, Modifier.padding(horizontal = 4.dp), color = theme.secondaryText,
            )
        }
    }
}

@Composable
fun Badge(count: Int) {
    val theme = LocalTheme.current
    Box(Modifier.size(24.dp).clip(CircleShape).background(theme.danger), contentAlignment = Alignment.Center) {
        T("$count", TextKind.Caption, color = androidx.compose.ui.graphics.Color.White, style = theme.font(TextKind.Caption, FontWeight.Bold))
    }
}

@Composable
private fun StatCard(
    title: String,
    value: String,
    detail: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector?,
    modifier: Modifier,
    onClick: () -> Unit,
) {
    val theme = LocalTheme.current
    ECard(modifier, onClick = onClick) {
        Eyebrow(title)
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.Bottom) {
            T(value, TextKind.Title, style = theme.font(TextKind.Title, FontWeight.Bold))
            Spacer(Modifier.width(6.dp))
            T(detail, TextKind.Footnote, Modifier.padding(bottom = 4.dp), color = theme.secondaryText)
        }
        if (icon != null) Unit
    }
}

/** The kind of memory the Atlas opens on, chosen from Home. */
object AtlasFilter {
    var type: String? = null
}
