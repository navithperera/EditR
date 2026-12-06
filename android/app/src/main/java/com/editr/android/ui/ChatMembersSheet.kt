package com.editr.android.ui

import com.editr.android.data.Computer
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AddCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.EmojiEvents
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.RemoveCircleOutline
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.editr.android.data.ChatMembers
import com.editr.android.data.ChatPerson
import kotlinx.coroutines.launch
import org.json.JSONObject

/**
 * The AIs in a chat, as in the panel beside a chat on the Mac: who is in it, how many of each AI
 * EditR runs, each one's model, effort and web search, and inviting AI chats from the Mac.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatMembersSheet(chat: String, close: () -> Unit) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val device by model.device.collectAsState()
    val chats by model.chats.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var members by remember { mutableStateOf<ChatMembers?>(null) }
    var busy by remember { mutableStateOf(false) }
    val canChange = device.canPost

    // Follow changes made on the Mac, or by the AIs, while the sheet is open.
    LaunchedEffect(chat, chats) { runCatching { model.members(chat) }.onSuccess { members = it }.onFailure { model.notice(it.message ?: "Couldn't load the chat's AIs.") } }
    fun change(method: String, params: JSONObject = JSONObject()) {
        busy = true
        scope.launch {
            try {
                model.changeChat(method, chat, params)?.let { members = it }
                if (method == "chat.close") close()
            } catch (e: Exception) {
                model.notice(e.message ?: "Couldn't change the chat.")
            } finally {
                busy = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = close,
        containerColor = theme.canvas,
        contentColor = theme.text,
    ) {
        val m = members
        if (m == null) {
            Box(Modifier.fillMaxWidth().padding(40.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = theme.primary) }
            return@ModalBottomSheet
        }
        LazyColumn(
            Modifier.fillMaxWidth().navigationBarsPadding(),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            item {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    T("AIs in this chat", TextKind.Title2, Modifier.weight(1f))
                    if (busy) CircularProgressIndicator(Modifier.size(20.dp), color = theme.primary, strokeWidth = 2.dp)
                }
                if (m.chat.council) {
                    T("Council mode: the AIs EditR runs here answer as one. The first leads.", TextKind.Footnote, color = theme.secondaryText)
                }
            }
            item {
                ESection("In the chat") {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                        Avatar("You", 30.dp)
                        Spacer(Modifier.width(12.dp))
                        Column {
                            T("You", TextKind.Headline)
                            T("Owner", TextKind.Caption, color = theme.secondaryText)
                        }
                    }
                    if (m.people.isEmpty()) {
                        Divider()
                        ERow("No AIs yet", "Add some below, or invite AI chats from your ${Computer.word}.")
                    }
                    m.people.forEach { who ->
                        Divider()
                        Person(who, m.chat.council, canChange, change = ::change)
                    }
                }
            }
            if (canChange && m.kinds.isNotEmpty()) {
                item {
                    ESection("Add AIs EditR runs", "New ones copy the newest one's model and settings. Up to ${m.maxSeats} of each.") {
                        m.kinds.forEachIndexed { i, kind ->
                            if (i > 0) Divider()
                            Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                                Avatar(if (kind.key.startsWith("lmstudio:")) "LM Studio" else kind.title, 26.dp)
                                Spacer(Modifier.width(12.dp))
                                T(kind.title, TextKind.Body, Modifier.weight(1f), maxLines = 1)
                                Counter(kind.count, m.maxSeats, enabled = !busy) { n ->
                                    change("chat.count", JSONObject().put("kind", kind.key).put("count", n))
                                }
                            }
                        }
                        if (m.addable.isNotEmpty()) {
                            Divider()
                            AddWithModel(m, enabled = !busy) { key, slug -> change("chat.add", JSONObject().put("kind", key).put("model", slug)) }
                        }
                    }
                    if (!m.lmStudio) {
                        T("Start LM Studio's local server on your ${Computer.word} to add its models.", TextKind.Caption, Modifier.padding(start = 6.dp, top = 4.dp), color = theme.secondaryText)
                    }
                }
            }
            item {
                ESection(
                    "Invite AI chats",
                    if (m.onAir) "Paste the invite into an AI app on your ${Computer.word} that's connected to EditR, such as Claude Code, Codex or the Claude desktop app. Phone AI apps can't join: they can't reach EditR's tools on your ${Computer.word}."
                    else "Off air: only you and the AIs EditR runs are here. Go on air to let AI chats on your ${Computer.word} join.",
                ) {
                    EToggle("On air", null, m.onAir) { on -> if (canChange) change("chat.onair", JSONObject().put("on", on)) }
                    if (m.onAir && m.invite.isNotBlank()) {
                        Divider()
                        Row(Modifier.padding(12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            EButton("Copy Invite", { copy(context, m.invite); model.notice("Invite copied.") }, Modifier.weight(1f), icon = Icons.Rounded.ContentCopy)
                            EButton("Share", { share(context, m.invite) }, Modifier.weight(1f), icon = Icons.Rounded.Share)
                        }
                    }
                }
            }
            if (m.removed.isNotEmpty()) {
                item {
                    ESection("Removed") {
                        m.removed.forEachIndexed { i, name ->
                            if (i > 0) Divider()
                            ERow(name, "Can't read or post") {
                                if (canChange) EButton("Allow", { change("chat.allow", JSONObject().put("name", name)) }, kind = ButtonKind.Plain)
                            }
                        }
                    }
                }
            }
            if (canChange) {
                item {
                    EButton("End Chat", { change("chat.close") }, Modifier.fillMaxWidth(), ButtonKind.Danger, Icons.Rounded.Close)
                    T("A chat that saves as it goes is saved first. You can continue it later from Saved chats.", TextKind.Caption, Modifier.padding(6.dp), color = theme.secondaryText)
                }
            }
        }
    }
}

@Composable
private fun Person(who: ChatPerson, council: Boolean, canChange: Boolean, change: (String, JSONObject) -> Unit) {
    val theme = LocalTheme.current
    val status = when {
        who.typing -> "writing…"
        who.onDevice -> "On your ${Computer.word}"
        who.hosted -> "Run by EditR"
        who.listening -> "Invited · listening"
        else -> "Invited from your ${Computer.word}"
    } + if (who.posts > 0) " · ${who.posts} messages" else ""
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Avatar(who.name, 30.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    T(who.name, TextKind.Headline, maxLines = 1)
                    if (who.leads) {
                        Spacer(Modifier.width(6.dp))
                        Icon(Icons.Rounded.EmojiEvents, "Leads the council", tint = theme.tertiary, modifier = Modifier.size(16.dp))
                    }
                }
                T(status, TextKind.Caption, color = if (who.typing) theme.primary else theme.secondaryText, maxLines = 1)
            }
            if (canChange) {
                IconButton(Icons.Rounded.RemoveCircleOutline, "Remove ${who.name}", theme.danger) { change("chat.remove", JSONObject().put("name", who.name)) }
            }
        }
        val setup = who.setup
        if (setup != null && canChange) {
            Column(Modifier.padding(start = 42.dp, top = 6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (setup.models.size > 1) {
                    ModelPicker(setup.model, setup.models) { slug -> change("chat.member", JSONObject().put("name", who.name).put("model", slug)) }
                }
                if (setup.efforts.isNotEmpty()) {
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        setup.efforts.forEach { e ->
                            val on = e == setup.effort || (setup.effort.isEmpty() && e == "medium")
                            Box(Modifier.clip(CircleShape).clickable { change("chat.member", JSONObject().put("name", who.name).put("effort", e)) }) {
                                EChip(effortName(e), if (on) theme.primary else null)
                            }
                        }
                    }
                }
                if (setup.search != null) {
                    Row(Modifier.clip(CircleShape).clickable { change("chat.member", JSONObject().put("name", who.name).put("search", !setup.search)) }) {
                        EChip(if (setup.search) "Web search on" else "Web search off", if (setup.search) theme.positive else null)
                    }
                }
                if (council && !who.leads) {
                    EButton("Lead the Council", { change("chat.lead", JSONObject().put("name", who.name)) }, kind = ButtonKind.Plain, icon = Icons.Rounded.EmojiEvents)
                }
            }
        }
    }
}

private fun effortName(e: String) = when (e) {
    "xhigh" -> "Extra high"
    "max" -> "Max"
    else -> e.replaceFirstChar { it.uppercase() }
}

@Composable
private fun ModelPicker(current: String, models: List<Pair<String, String>>, pick: (String) -> Unit) {
    val theme = LocalTheme.current
    var open by remember { mutableStateOf(false) }
    Box {
        Row(Modifier.clip(CircleShape).clickable { open = true }, verticalAlignment = Alignment.CenterVertically) {
            EChip("Model: " + (models.firstOrNull { it.first == current }?.second ?: current.ifBlank { "Default" }))
            Icon(Icons.Rounded.ExpandMore, null, tint = theme.secondaryText, modifier = Modifier.size(18.dp))
        }
        DropdownMenu(open, { open = false }, containerColor = theme.surfaceHigh) {
            models.forEach { (slug, name) ->
                DropdownMenuItem(
                    text = { Text(name, style = theme.font(TextKind.Body, if (slug == current) FontWeight.SemiBold else null), color = theme.text) },
                    onClick = { open = false; if (slug != current) pick(slug) },
                )
            }
        }
    }
}

/** − count + for how many of one AI are in the chat. */
@Composable
private fun Counter(value: Int, max: Int, enabled: Boolean, set: (Int) -> Unit) {
    val theme = LocalTheme.current
    Row(
        Modifier.clip(CircleShape).background(theme.secondaryContainer).padding(2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(Icons.Rounded.Remove, "One fewer", if (value > 0) theme.text else theme.secondaryText.copy(alpha = 0.4f)) {
            if (enabled && value > 0) set(value - 1)
        }
        Text("$value", Modifier.widthIn(min = 20.dp), style = theme.font(TextKind.Headline), color = theme.text)
        IconButton(Icons.Rounded.Add, "One more", if (value < max) theme.text else theme.secondaryText.copy(alpha = 0.4f)) {
            if (enabled && value < max) set(value + 1)
        }
    }
}

@Composable
private fun AddWithModel(m: ChatMembers, enabled: Boolean, add: (String, String) -> Unit) {
    val theme = LocalTheme.current
    var open by remember { mutableStateOf(false) }
    Column {
        ERow("Add AI with a model…", null, Icons.Rounded.AddCircle, onClick = { open = !open }) {
            Icon(Icons.Rounded.ExpandMore, null, tint = theme.secondaryText)
        }
        if (open) {
            m.addable.forEach { ai ->
                Text(ai.title, Modifier.padding(start = 52.dp, top = 6.dp), style = theme.eyebrow, color = theme.secondaryText)
                ai.models.forEach { (slug, name) ->
                    Row(
                        Modifier.fillMaxWidth().clickable(enabled = enabled) { add(ai.key, slug); open = false }
                            .padding(start = 52.dp, end = 16.dp, top = 10.dp, bottom = 10.dp),
                    ) { T(name, TextKind.Body) }
                }
            }
            Spacer(Modifier.height(6.dp))
        }
    }
}

private fun copy(context: Context, text: String) {
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("EditR invite", text))
}

private fun share(context: Context, text: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
    context.startActivity(Intent.createChooser(send, "Share the invite").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}
