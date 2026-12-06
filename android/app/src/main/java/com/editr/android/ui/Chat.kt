package com.editr.android.ui

import com.editr.android.data.Computer
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.editr.android.data.Post
import com.editr.android.net.Link
import kotlinx.coroutines.launch
import java.time.ZoneId
import java.time.format.DateTimeFormatter

@Composable
fun ChatList() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val insets = LocalInsets.current
    val chats by model.chats.collectAsState()
    val saved by model.saved.collectAsState()
    val device by model.device.collectAsState()
    val link by model.link.collectAsState()
    val scope = rememberCoroutineScope()
    LaunchedEffect(link) { if (link == Link.Online) runCatching { model.refreshChats() } }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.padding(12), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (device.chat == "off") {
            item { Empty("Chats are off for this phone", "Turn them on for this phone on your ${Computer.word} in Settings › Devices.") }
            return@LazyColumn
        }
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Eyebrow("Open on your ${Computer.word}", Modifier.weight(1f).padding(start = 4.dp))
                if (device.canPost) {
                    EButton("New Chat", {
                        scope.launch {
                            runCatching { model.newChat() }.onSuccess { nav.go(Screen.Room(it)) }
                                .onFailure { model.notice(it.message ?: "Couldn't start a chat.") }
                        }
                    }, kind = ButtonKind.Plain, icon = Icons.Rounded.Add, enabled = link == Link.Online)
                }
            }
        }
        if (chats.isEmpty()) item { Empty(if (link == Link.Online) "No chats are open" else "Offline", "Chats live in EditR on your ${Computer.word} while it's open.") }
        items(chats, key = { it.id }) { c ->
            ECard(Modifier.fillMaxWidth(), onClick = { nav.go(Screen.Room(c.id)) }) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            T(c.title, TextKind.Headline, Modifier.weight(1f, fill = false), maxLines = 1)
                            Spacer(Modifier.width(8.dp))
                            EChip(if (c.council) "Council" else "Group", if (c.council) theme.tertiary else null)
                        }
                        Spacer(Modifier.height(6.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Faces(c.members)
                            Spacer(Modifier.width(8.dp))
                            T(
                                when {
                                    c.typing.isNotEmpty() -> "${c.typing.joinToString()} writing…"
                                    c.busy -> "Working…"
                                    c.onAir -> "On air"
                                    c.members.isEmpty() -> "No AIs yet"
                                    else -> c.members.joinToString()
                                },
                                TextKind.Footnote, color = if (c.typing.isNotEmpty() || c.busy) theme.primary else theme.secondaryText, maxLines = 1,
                            )
                        }
                    }
                    Icon(Icons.Rounded.ChevronRight, null, tint = theme.secondaryText)
                }
            }
        }
        if (saved.isNotEmpty()) {
            item { Eyebrow("Saved chats", Modifier.padding(start = 4.dp, top = 10.dp)) }
            saved.groupBy { it.project.ifBlank { "Other" } }.forEach { (project, list) ->
                item(key = "project:$project") {
                    ESection(project) {
                        list.forEachIndexed { i, s ->
                            if (i > 0) Divider()
                            ERow(s.title, s.updated.take(10), onClick = { nav.go(Screen.Saved(s.id)) }) {
                                Icon(Icons.Rounded.ChevronRight, null, tint = theme.secondaryText)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Faces(names: List<String>) {
    Row {
        names.take(4).forEachIndexed { i, n -> Box(Modifier.offset(x = (-8 * i).dp)) { Avatar(n, 22.dp) } }
    }
}

@Composable
fun RoomScreen(id: String) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val insets = LocalInsets.current
    val chats by model.chats.collectAsState()
    val all by model.posts.collectAsState()
    val device by model.device.collectAsState()
    val link by model.link.collectAsState()
    val chat = chats.firstOrNull { it.id == id }
    val posts = all[id] ?: emptyList()
    var draft by rememberSaveable(id) { mutableStateOf("") }
    var showMembers by rememberSaveable(id) { mutableStateOf(false) }
    if (showMembers) ChatMembersSheet(id) { showMembers = false }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    LaunchedEffect(id, link) { if (link == Link.Online) runCatching { model.openChat(id) } }
    LaunchedEffect(posts.size) { if (posts.isNotEmpty()) list.animateScrollToItem(posts.size) }

    Column(Modifier.fillMaxSize().imePadding()) {
        LazyColumn(
            Modifier.weight(1f), state = list,
            contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = insets.top + 8.dp, bottom = 12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            item {
                Column(Modifier.fillMaxWidth().padding(bottom = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    T(chat?.title ?: "Chat", TextKind.Title2)
                    if (chat != null) {
                        Spacer(Modifier.height(4.dp))
                        Row(
                            Modifier.clip(CircleShape).clickable { showMembers = true }.padding(horizontal = 8.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Faces(chat.members)
                            Spacer(Modifier.width(6.dp))
                            EChip(if (chat.members.isEmpty()) "Add AIs" else "AIs · ${chat.members.size}", theme.primary)
                        }
                        if (device.canPost) {
                            Spacer(Modifier.height(10.dp))
                            ESegmented(
                                listOf(false to "Group", true to "Council"), chat.council,
                                { on -> scope.launch { runCatching { model.setCouncil(id, on) } } }, Modifier.widthIn(max = 260.dp),
                            )
                            Spacer(Modifier.height(4.dp))
                            T(
                                if (chat.council) "The chat's AIs work it out together and answer as one." else "Each AI answers in turn. @Name one to hear only from it.",
                                TextKind.Caption, color = theme.secondaryText,
                            )
                        }
                    } else {
                        T("This chat was closed on your ${Computer.word}.", TextKind.Footnote, color = theme.secondaryText)
                    }
                }
            }
            items(posts, key = { it.id }) { p -> Bubble(p, posts) }
            if (chat != null && (chat.typing.isNotEmpty() || chat.busy)) {
                item { T(if (chat.typing.isNotEmpty()) "${chat.typing.joinToString()} writing…" else "Working…", TextKind.Footnote, Modifier.padding(8.dp), color = theme.primary) }
            }
        }
        if (device.canPost && chat != null) {
            Composer(draft, { draft = it }, enabled = link == Link.Online && !(chat.council && chat.busy), council = chat.council) {
                val text = draft
                draft = ""
                scope.launch {
                    runCatching { model.say(id, text) }.onFailure {
                        draft = text
                        model.notice(it.message ?: "Couldn't send.")
                    }
                }
            }
        }
    }
}

@Composable
private fun Composer(text: String, change: (String) -> Unit, enabled: Boolean, council: Boolean, send: () -> Unit) {
    val theme = LocalTheme.current
    val haze = LocalHaze.current
    Row(
        Modifier.fillMaxWidth()
            .then(if (theme.isNative) Modifier.glass(haze, theme, RoundedCornerShape(0.dp)) else Modifier.background(theme.canvas))
            .navigationBarsPadding()
            .padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        EField(text, change, if (council) "Ask the council…" else "Message · @Name to address an AI", Modifier.weight(1f), singleLine = false)
        Spacer(Modifier.width(6.dp))
        Box(
            Modifier.size(46.dp).clip(CircleShape).background(if (enabled && text.isNotBlank()) theme.primary else theme.secondaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            IconButton(Icons.AutoMirrored.Rounded.Send, "Send", if (enabled && text.isNotBlank()) theme.onPrimary else theme.secondaryText) {
                if (enabled && text.isNotBlank()) send()
            }
        }
    }
}

private val time = DateTimeFormatter.ofPattern("HH:mm").withZone(ZoneId.systemDefault())

@Composable
fun Bubble(p: Post, all: List<Post>) {
    val theme = LocalTheme.current
    val index = all.indexOf(p)
    val showName = !p.mine && (index <= 0 || all[index - 1].sender != p.sender)
    val shape = RoundedCornerShape(if (theme.style == Style.Folio) 10.dp else 20.dp)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = if (p.mine) Arrangement.End else Arrangement.Start, verticalAlignment = Alignment.Top) {
        if (!p.mine) {
            if (showName) Avatar(p.sender, 30.dp) else Spacer(Modifier.width(30.dp))
            Spacer(Modifier.width(8.dp))
        }
        Column(Modifier.widthIn(max = 300.dp), horizontalAlignment = if (p.mine) Alignment.End else Alignment.Start) {
            if (showName) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    T(p.sender, TextKind.Caption, color = theme.secondaryText)
                    p.date?.let { Text("  " + time.format(it), style = theme.font(TextKind.Caption), color = theme.secondaryText) }
                }
                Spacer(Modifier.height(2.dp))
            }
            SelectionContainer {
                Text(
                    p.message,
                    Modifier.clip(shape)
                        .background(if (p.mine) theme.primary else theme.surface)
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    style = theme.font(TextKind.Body), color = if (p.mine) theme.onPrimary else theme.text,
                )
            }
        }
    }
}

@Composable
fun SavedChatScreen(id: String) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val device by model.device.collectAsState()
    val scope = rememberCoroutineScope()
    val insets = LocalInsets.current
    var title by remember { mutableStateOf("") }
    var posts by remember { mutableStateOf<List<Post>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(id) {
        runCatching { model.savedChat(id) }.onSuccess { (t, p) -> title = t; posts = p }.onFailure { error = it.message }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.padding(12), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        item {
            T(title.ifBlank { "Saved chat" }, TextKind.Title2)
            T("Saved in your memory folder on your ${Computer.word}.", TextKind.Footnote, color = theme.secondaryText)
            if (device.canPost) {
                Spacer(Modifier.height(10.dp))
                EButton("Continue This Chat", {
                    scope.launch {
                        runCatching { model.continueChat(id) }
                            .onSuccess { chat -> nav.back(); nav.go(Screen.Room(chat)) }
                            .onFailure { model.notice(it.message ?: "Couldn't continue the chat.") }
                    }
                }, Modifier.fillMaxWidth(), ButtonKind.Primary)
            }
            Spacer(Modifier.height(10.dp))
        }
        if (error != null) item { Empty("Couldn't open this chat", error ?: "") }
        items(posts, key = { it.id }) { Bubble(it, posts) }
    }
}
