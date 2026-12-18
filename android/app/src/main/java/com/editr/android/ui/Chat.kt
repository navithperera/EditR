package com.editr.android.ui

import com.editr.android.data.Computer
import androidx.activity.result.PickVisualMediaRequest
import androidx.compose.foundation.Image
import androidx.compose.material.icons.rounded.AddPhotoAlternate
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import com.editr.android.data.ChatSummary
import kotlin.math.roundToInt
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
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.automirrored.rounded.VolumeOff
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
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
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.AlertDialog
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.editr.android.data.Post
import com.editr.android.net.Link
import kotlinx.coroutines.launch
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * Chats as on the Mac: New chat and Search as rows at the top, then one Recents list, one line
 * a chat, with chats open on the Mac first and saved chats after, newest first; saved chats in
 * a project follow under the project's name. Each chat's ⋯ menu renames or deletes it, and closes
 * an open one, on the Mac. Go Live sessions are in Settings › History instead.
 */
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
    var searching by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var renaming by remember { mutableStateOf<ChatTarget?>(null) }
    var deleting by remember { mutableStateOf<ChatTarget?>(null) }
    LaunchedEffect(link) { if (link == Link.Online) runCatching { model.refreshChats() } }
    fun change(what: String, action: suspend () -> Unit) {
        scope.launch { runCatching { action() }.onFailure { model.notice(it.message ?: "Couldn't $what the chat.") } }
    }
    /** Rename… and Delete… for a chat, when this phone may change chats. */
    fun menu(target: ChatTarget): List<Pair<String, () -> Unit>> =
        if (!device.canPost || link != Link.Online) emptyList()
        else listOf("Rename…" to { renaming = target }, "Delete…" to { deleting = target })

    val q = query.trim()
    // As on the Mac: an untouched new chat isn't listed, and a saved chat that's open is listed once.
    val open = chats.filter { !it.untouched && (q.isEmpty() || it.title.contains(q, ignoreCase = true)) }
    val openSaved = chats.map { it.savedId }.filter { it.isNotEmpty() }.toSet()
    // Go Live sessions are in Settings › History, as on the Mac, not in the chat list.
    val kept = saved.filter { !it.isGoLive && it.id !in openSaved }.filter { q.isEmpty() || it.title.contains(q, ignoreCase = true) || it.project.contains(q, ignoreCase = true) }
        .sortedByDescending { it.updated }
    val loose = kept.filter { it.project.isBlank() }
    val projects = kept.filter { it.project.isNotBlank() }.groupBy { it.project }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.padding(12), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        if (device.chat == "off") {
            item { Empty("Chats are off for this phone", "Turn them on for this phone on your ${Computer.word} in Settings › Devices.") }
            return@LazyColumn
        }
        if (device.canPost) {
            item(key = "new") {
                ListRow("New chat", Icons.Rounded.Add, enabled = link == Link.Online) {
                    scope.launch {
                        runCatching { model.newChat() }.onSuccess { nav.go(Screen.Room(it)) }
                            .onFailure { model.notice(it.message ?: "Couldn't start a chat.") }
                    }
                }
            }
        }
        item(key = "search") {
            if (searching) {
                EField(query, { query = it }, "Search chats", Modifier.padding(vertical = 4.dp), leading = Icons.Rounded.Search)
            } else {
                ListRow("Search", Icons.Rounded.Search) { searching = true }
            }
        }
        item(key = "recents") { Eyebrow("Recents", Modifier.padding(start = 12.dp, top = 14.dp, bottom = 4.dp)) }
        if (open.isEmpty() && loose.isEmpty() && projects.isEmpty()) {
            item(key = "none") {
                T(
                    if (q.isNotEmpty()) "Nothing matches." else if (link == Link.Online) "No chats yet. Start one with New chat." else "Offline. Chats live in EditR on your ${Computer.word}.",
                    TextKind.Footnote, Modifier.padding(horizontal = 12.dp, vertical = 8.dp), color = theme.secondaryText,
                )
            }
        }
        items(open, key = { "open:" + it.id }) { c ->
            ChatRow(
                c.title,
                when {
                    c.typing.isNotEmpty() -> "Writing…"
                    c.busy -> "Working…"
                    c.onAir -> "On air"
                    else -> modeTitle(c.mode)
                },
                working = c.typing.isNotEmpty() || c.busy, live = true,
                menu = ChatTarget(c.id, open = true, c.title, c.saved).let { target ->
                    val items = menu(target)
                    if (items.isEmpty()) items
                    else listOf(items[0], "Close on your ${Computer.word}" to { change("close") { model.changeChat("chat.close", c.id) } }, items[1])
                },
            ) { nav.go(Screen.Room(c.id)) }
        }
        items(loose, key = { "saved:" + it.id }) { s ->
            ChatRow(s.title, shortDate(s.updated), menu = menu(ChatTarget(s.id, open = false, s.title, saved = true))) { nav.go(Screen.Saved(s.id)) }
        }
        projects.forEach { (project, list) ->
            item(key = "project:$project") { Eyebrow(project, Modifier.padding(start = 12.dp, top = 14.dp, bottom = 4.dp)) }
            items(list, key = { "saved:" + it.id }) { s ->
                ChatRow(s.title, shortDate(s.updated), menu = menu(ChatTarget(s.id, open = false, s.title, saved = true))) { nav.go(Screen.Saved(s.id)) }
            }
        }
    }
    renaming?.let { target ->
        var title by remember(target) { mutableStateOf(target.title) }
        AlertDialog(
            onDismissRequest = { renaming = null },
            title = { T("Rename chat", TextKind.Title3) },
            text = { EField(title, { title = it }, "Chat name") },
            confirmButton = {
                EButton("Rename", {
                    renaming = null
                    change("rename") { model.renameChat(target.id, target.open, title.trim()) }
                }, kind = ButtonKind.Primary, enabled = title.isNotBlank() && title.trim() != target.title)
            },
            dismissButton = { EButton("Cancel", { renaming = null }, kind = ButtonKind.Plain) },
            containerColor = theme.surfaceHigh,
        )
    }
    deleting?.let { target ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { T("Delete \u201C${target.title}\u201D?", TextKind.Title3) },
            text = {
                T(
                    when {
                        !target.saved -> "It closes on your ${Computer.word} without being saved."
                        target.open -> "It closes on your ${Computer.word} and moves to the Trash there, where you can still recover it."
                        else -> "It moves to the Trash on your ${Computer.word}, where you can still recover it."
                    },
                    TextKind.Callout,
                )
            },
            confirmButton = {
                EButton("Delete", {
                    deleting = null
                    change("delete") { model.deleteChat(target.id, target.open) }
                }, kind = ButtonKind.Danger)
            },
            dismissButton = { EButton("Cancel", { deleting = null }, kind = ButtonKind.Plain) },
            containerColor = theme.surfaceHigh,
        )
    }
}

/** A chat the ⋯ menu acts on: open on the Mac (by chat id) or saved (by saved id). */
private data class ChatTarget(val id: String, val open: Boolean, val title: String, val saved: Boolean)

/** A row like a chat's, for New chat and Search. */
@Composable
private fun ListRow(title: String, icon: androidx.compose.ui.graphics.vector.ImageVector, enabled: Boolean = true, onClick: () -> Unit) {
    val theme = LocalTheme.current
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(theme.controlRadius)).clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, tint = if (enabled) theme.text else theme.secondaryText, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(12.dp))
        T(title, TextKind.Body, color = if (enabled) theme.text else theme.secondaryText, maxLines = 1)
    }
}

/** One chat on one line: its title, then its state or date, and a ⋯ menu; an open chat has a dot. */
@Composable
private fun ChatRow(
    title: String,
    detail: String,
    working: Boolean = false,
    live: Boolean = false,
    menu: List<Pair<String, () -> Unit>> = emptyList(),
    onClick: () -> Unit,
) {
    val theme = LocalTheme.current
    var showing by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(theme.controlRadius)).clickable(onClick = onClick)
            .padding(start = 12.dp, end = if (menu.isNotEmpty()) 0.dp else 12.dp, top = 4.dp, bottom = 4.dp).height(40.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(20.dp)) {
            if (live) Box(Modifier.size(7.dp).clip(CircleShape).background(if (working) theme.primary else theme.secondaryText.copy(alpha = 0.6f)))
        }
        Spacer(Modifier.width(12.dp))
        T(title, TextKind.Body, Modifier.weight(1f), maxLines = 1)
        Spacer(Modifier.width(8.dp))
        T(detail, TextKind.Footnote, color = if (working) theme.primary else theme.secondaryText, maxLines = 1)
        if (menu.isNotEmpty()) {
            Box {
                IconButton(Icons.Rounded.MoreHoriz, "More for $title", theme.secondaryText) { showing = true }
                DropdownMenu(showing, { showing = false }, containerColor = theme.surfaceHigh) {
                    menu.forEach { (label, act) ->
                        DropdownMenuItem(
                            text = { T(label, TextKind.Body, color = if (label.startsWith("Delete")) theme.danger else theme.text) },
                            onClick = { showing = false; act() },
                        )
                    }
                }
            }
        }
    }
}

/** "13 Dec" for a saved chat's ISO date, or the date as given. */
private fun shortDate(iso: String): String =
    runCatching {
        java.time.OffsetDateTime.parse(iso).atZoneSameInstant(ZoneId.systemDefault())
            .format(DateTimeFormatter.ofPattern("d MMM"))
    }.getOrElse { iso.take(10) }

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
    /** Photos chosen for the next message, made small enough to send: (name, JPEG bytes). */
    var photos by remember(id) { mutableStateOf<List<Pair<String, ByteArray>>>(emptyList()) }
    var showMembers by rememberSaveable(id) { mutableStateOf(false) }
    /** The issue the owner closed on the phone; a different one shows again. */
    var dismissed by rememberSaveable(id) { mutableStateOf("") }
    if (showMembers) ChatMembersSheet(id) { showMembers = false }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    // With Computer Use control, messages from the phone reach the working AI mid-task.
    val steers = device.canControlComputer && chat != null && chat.computerUse != "off"
    val live = remember(id) {
        PhoneLive(context.applicationContext, send = { text ->
            model.launch {
                runCatching { if (device.canControlComputer) model.steer(id, text, spoken = true) else model.say(id, text, spoken = true) }
                    .onFailure { model.notice(it.message ?: "Couldn't send.") }
            }
        }, failed = { model.notice(it) })
    }
    DisposableEffect(id) { onDispose { live.stop() } }
    val liveOn by live.on.collectAsState()
    val liveLevel by live.level.collectAsState()
    val pickPhotos = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia(PHOTOS_PER_MESSAGE)) { uris ->
        if (uris.isEmpty()) return@rememberLauncherForActivityResult
        model.launch {
            val made = withContext(Dispatchers.IO) { uris.take(PHOTOS_PER_MESSAGE).mapNotNull { shrinkPhoto(context, it) } }
            if (made.size < uris.size) model.notice("Some photos couldn't be read.")
            photos = (photos + made).take(PHOTOS_PER_MESSAGE)
        }
    }
    val askMic = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        if (allowed) live.start() else model.notice("Allow the microphone for EditR to use Live.")
    }
    fun toggleLive() {
        when {
            liveOn -> live.stop()
            ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED -> live.start()
            else -> askMic.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
    // Replies are read aloud on the phone while Live is on.
    var lastHeard by remember(id) { mutableStateOf(posts.lastOrNull()?.id ?: 0) }
    LaunchedEffect(posts.size, liveOn) {
        val fresh = posts.filter { it.id > lastHeard }
        lastHeard = posts.lastOrNull()?.id ?: lastHeard
        if (liveOn) fresh.filter { !it.mine }.forEach { live.reply(it.sender, it.message, (chat?.members?.size ?: 0) > 1) }
    }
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
                                modes.map { it to modeTitle(it) }, chat.mode,
                                { mode ->
                                    scope.launch {
                                        runCatching { model.setMode(id, mode) }.onFailure { model.notice(it.message ?: "Couldn't change the mode.") }
                                    }
                                },
                                Modifier.widthIn(max = 320.dp),
                            )
                            Spacer(Modifier.height(4.dp))
                            AnimatedContent(chat.mode, transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "mode") { mode ->
                                T(
                                    when (mode) {
                                        "solo" -> "One AI answers. The effort slider picks its model."
                                        "council" -> "The chat's AIs work it out together and answer as one."
                                        else -> "Each AI answers in turn. @Name one to hear only from it."
                                    },
                                    TextKind.Caption, color = theme.secondaryText,
                                )
                            }
                        }
                    } else {
                        T("This chat was closed on your ${Computer.word}.", TextKind.Footnote, color = theme.secondaryText)
                    }
                }
            }
            if (chat != null && device.canWatchComputer && (device.canControlComputer || chat.computerUse != "off")) {
                item(key = "computer") { ComputerPanel(chat) }
            }
            items(posts, key = { it.id }) { p -> Bubble(p, posts, chat = id) }
            // What went wrong on the computer, such as an AI app's own error, as the Mac shows it under the chat.
            if (chat != null && chat.issue.isNotBlank() && chat.issue != dismissed) {
                item(key = "issue") { IssueBanner(chat.issue) { dismissed = chat.issue } }
            }
            if (chat != null && (chat.typing.isNotEmpty() || chat.busy)) {
                item {
                    Row(Modifier.padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        // The style's thinking mark, as on the Mac: Retro's crest, Folio's nib, Bloom's shape, Native's dots.
                        ThinkingMark(writing = chat.typing.isNotEmpty())
                        Spacer(Modifier.width(8.dp))
                        T(if (chat.typing.isNotEmpty()) "${chat.typing.joinToString()} writing…" else "Working…", TextKind.Footnote, color = theme.primary)
                    }
                }
            }
        }
        if (device.canPost && chat != null) {
            if (liveOn) LiveStrip(live)
            AnimatedVisibility(chat.isSolo && chat.levels.isNotEmpty(), enter = fadeIn() + expandVertically(), exit = fadeOut() + shrinkVertically()) {
                SoloSlider(chat, enabled = link == Link.Online) { level ->
                    scope.launch {
                        runCatching { model.setLevel(id, level) }.onFailure { model.notice(it.message ?: "Couldn't change the model.") }
                    }
                }
            }
            if (photos.isNotEmpty()) PendingPhotos(photos) { photos = photos - it }
            Composer(
                draft, { draft = it }, enabled = link == Link.Online && !(chat.council && chat.busy), council = chat.council,
                placeholder = if (chat.isSolo) "Message ${chat.levels.getOrNull(chat.level ?: -1)?.name ?: chat.solo.ifBlank { "the AI" }}…" else null,
                live = liveOn, liveLevel = liveLevel, onLive = if (chat.council) null else ({ toggleLive() }), steers = steers,
                hasPhotos = photos.isNotEmpty(),
                // The council reads words only; Computer Use steering is words too.
                onPhotos = if (chat.council || steers) null else ({
                    pickPhotos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                }),
            ) {
                val text = draft
                val sending = photos
                draft = ""
                photos = emptyList()
                scope.launch {
                    runCatching { if (steers) model.steer(id, text) else model.say(id, text, photos = sending) }.onFailure {
                        draft = text
                        photos = sending
                        model.notice(it.message ?: "Couldn't send.")
                    }
                }
            }
        }
    }
}

private val modes = listOf("solo", "group", "council")

private fun modeTitle(mode: String) = when (mode) {
    "solo" -> "Solo"
    "council" -> "Council"
    else -> "Group"
}

/**
 * Solo's model and effort, as on the Mac: a chip names the stop's model and effort, and opens a
 * panel with the effort slider. Each stop is a model with its own effort, set in Settings ›
 * Chats there. The name changes in place as it moves, a tick marks each stop, and the Mac hears
 * the stop when the slider is let go.
 */
@Composable
private fun SoloSlider(chat: ChatSummary, enabled: Boolean, choose: (Int) -> Unit) {
    val theme = LocalTheme.current
    val haptics = LocalHapticFeedback.current
    val count = chat.levels.size
    var open by remember(chat.id) { mutableStateOf(false) }
    var dragging by remember(chat.id) { mutableStateOf<Float?>(null) }
    val shown = dragging?.roundToInt() ?: chat.level
    val stop = shown?.let { chat.levels.getOrNull(it) }
    val effort = stop?.let { s -> s.effort.ifBlank { s.word }.replaceFirstChar { it.uppercase() } } ?: ""
    val shape = RoundedCornerShape(if (theme.ruled) theme.controlRadius else 16.dp)
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 2.dp)) {
        AnimatedVisibility(open, enter = fadeIn() + expandVertically(), exit = fadeOut() + shrinkVertically()) {
            Column(
                Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(shape).background(theme.surfaceHigh)
                    .padding(horizontal = 16.dp, vertical = 12.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Spacer(Modifier.width(44.dp))
                    // The name changes in place: nothing slides as the stop changes.
                    Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                        val word = stop?.word ?: "Custom"
                        if (theme.style == Style.Retro) {
                            T(word.uppercase(), color = theme.text, maxLines = 1,
                                style = theme.mono.copy(fontSize = 20.sp, fontWeight = FontWeight.Bold))
                        } else {
                            T(word, TextKind.Headline, color = theme.primary, maxLines = 1)
                        }
                        T(
                            stop?.let { it.name + if (it.effort.isBlank()) "" else " · ${it.effort}" } ?: chat.solo.ifBlank { "Not on the slider" },
                            TextKind.Footnote, color = theme.secondaryText, maxLines = 1,
                        )
                    }
                    if (chat.level != chat.levelStart && enabled) {
                        IconButton(Icons.Rounded.Refresh, "Back to the usual stop", theme.secondaryText) { choose(chat.levelStart) }
                    } else {
                        Spacer(Modifier.width(44.dp))
                    }
                }
                if (count > 1) {
                    StyledSlider(
                        value = dragging ?: (chat.level ?: 0).toFloat(),
                        onValueChange = { value ->
                            if (value.roundToInt() != (dragging ?: (chat.level ?: -1).toFloat()).roundToInt()) {
                                haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                            }
                            dragging = value
                        },
                        onValueChangeFinished = {
                            val level = dragging?.roundToInt()
                            if (level != null && level != chat.level) choose(level)
                            dragging = null
                        },
                        label = "Effort", valueLabel = stop?.let { "${it.word}, ${it.name}" } ?: "Not on the slider",
                        range = 0f..(count - 1).toFloat(), steps = (count - 2).coerceAtLeast(0), enabled = enabled,
                        purpose = SliderPurpose.Level, active = chat.busy, modifier = Modifier.fillMaxWidth(),
                        marks = chat.levels.map { it.word },
                    )
                } else {
                    T("Add stops in Settings › Chats on your ${Computer.word} to switch models here.", TextKind.Footnote, color = theme.secondaryText)
                }
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            Row(
                Modifier.clip(shape).background(theme.secondaryContainer)
                    .clickable(onClickLabel = if (open) "Hide effort" else "Change effort") { open = !open }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                T(stop?.name ?: chat.solo.ifBlank { "No AI" }, TextKind.Subheadline, color = theme.text, maxLines = 1)
                if (effort.isNotEmpty()) {
                    Spacer(Modifier.width(5.dp))
                    T(effort, TextKind.Subheadline, color = theme.secondaryText, maxLines = 1)
                }
            }
        }
    }
}

/** A problem in the chat on the computer, in orange as the Mac shows it, which the owner can close here. */
@Composable
private fun IssueBanner(text: String, close: () -> Unit) {
    val theme = LocalTheme.current
    val orange = androidx.compose.ui.graphics.Color(0xFFE8890C)
    Row(
        Modifier.fillMaxWidth().padding(vertical = 4.dp).clip(RoundedCornerShape(if (theme.ruled) theme.cardRadius else 14.dp))
            .background(orange.copy(alpha = 0.12f)).padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Rounded.WarningAmber, null, tint = orange, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(8.dp))
        SelectionContainer(Modifier.weight(1f)) { T(text, TextKind.Footnote, color = theme.text) }
        IconButton(Icons.Rounded.Close, "Close", theme.secondaryText) { close() }
    }
}

/** Live voice above the message box: what the phone hears, reading replies aloud, and ending Live. */
@Composable
private fun LiveStrip(live: PhoneLive) {
    val theme = LocalTheme.current
    val heard by live.heard.collectAsState()
    val speaking by live.speaking.collectAsState()
    val level by live.level.collectAsState()
    var reads by remember { mutableStateOf(live.readsReplies) }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp).clip(RoundedCornerShape(14.dp))
            .background(theme.primary.copy(alpha = 0.12f)).padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Rounded.GraphicEq, null, tint = theme.primary.copy(alpha = 0.5f + level / 2), modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(8.dp))
        Column(Modifier.weight(1f)) {
            T(if (speaking) "Speaking…" else if (heard.isEmpty()) "Live: listening" else "Hearing you…", TextKind.Caption, color = theme.primary)
            T(heard.ifEmpty { "Talk and pause; it's sent to the chat on your ${Computer.word}." }, TextKind.Footnote,
                color = theme.secondaryText, maxLines = 1)
        }
        if (speaking) {
            IconButton(Icons.AutoMirrored.Rounded.VolumeOff, "Stop speaking", theme.text) { live.stopSpeaking() }
        } else {
            IconButton(if (reads) Icons.AutoMirrored.Rounded.VolumeUp else Icons.AutoMirrored.Rounded.VolumeOff, if (reads) "Don't read replies" else "Read replies aloud", theme.text) {
                reads = !reads
                live.readsReplies = reads
            }
        }
        IconButton(Icons.Rounded.Close, "End Live", theme.text) { live.stop() }
    }
}

@Composable
private fun Composer(
    text: String,
    change: (String) -> Unit,
    enabled: Boolean,
    council: Boolean,
    live: Boolean = false,
    liveLevel: Float = 0f,
    onLive: (() -> Unit)? = null,
    steers: Boolean = false,
    placeholder: String? = null,
    hasPhotos: Boolean = false,
    onPhotos: (() -> Unit)? = null,
    send: () -> Unit,
) {
    val theme = LocalTheme.current
    val haze = LocalHaze.current
    val ready = enabled && (text.isNotBlank() || hasPhotos)
    Row(
        Modifier.fillMaxWidth()
            .then(if (theme.isNative) Modifier.glass(haze, theme, RoundedCornerShape(0.dp)) else Modifier.background(theme.canvas))
            .navigationBarsPadding()
            .padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        if (onPhotos != null) {
            Box(Modifier.size(46.dp), contentAlignment = Alignment.Center) {
                IconButton(Icons.Rounded.AddPhotoAlternate, "Add photos", if (enabled) theme.text else theme.secondaryText) {
                    if (enabled) onPhotos()
                }
            }
            Spacer(Modifier.width(2.dp))
        }
        EField(
            text, change,
            when {
                council -> "Ask the council…"
                steers -> "Message, or steer Computer Use"
                placeholder != null -> placeholder
                else -> "Message · @Name to address an AI"
            },
            Modifier.weight(1f), singleLine = false,
        )
        Spacer(Modifier.width(6.dp))
        if (onLive != null && enabled && text.isBlank() && !hasPhotos) {
            // The Live button in the style, with a red dot that pulses while on air, as on the Mac.
            Box(
                Modifier.clip(if (theme.style == Style.Retro) RoundedCornerShape(3.dp) else CircleShape)
                    .clickable(onClickLabel = if (live) "End Live" else "Live voice") { onLive() }
                    .semantics { contentDescription = if (live) "End Live" else "Live voice" },
            ) { LiveMark(live, liveLevel) }
            Spacer(Modifier.width(6.dp))
        }
        Box(
            Modifier.size(46.dp).clip(CircleShape).background(if (ready) theme.primary else theme.secondaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            IconButton(Icons.AutoMirrored.Rounded.Send, "Send", if (ready) theme.onPrimary else theme.secondaryText) {
                if (ready) send()
            }
        }
    }
}

private val time = DateTimeFormatter.ofPattern("HH:mm").withZone(ZoneId.systemDefault())

@Composable
fun Bubble(p: Post, all: List<Post>, chat: String? = null) {
    val theme = LocalTheme.current
    val index = all.indexOf(p)
    val showName = !p.mine && (index <= 0 || all[index - 1].sender != p.sender)
    val shape = RoundedCornerShape(if (theme.ruled) theme.cardRadius else 20.dp)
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
            if (p.attachments.isNotEmpty()) {
                Attachments(p.attachments, chat, p.mine)
                Spacer(Modifier.height(4.dp))
            }
            if (p.message.isBlank()) {
                // A message of photos alone.
            } else if (!p.mine && !p.spoken) {
                // AIs' replies read as Markdown, as on the Mac; your own stay exactly as typed.
                SelectionContainer {
                    Box(Modifier.clip(shape).background(theme.surface).padding(horizontal = 14.dp, vertical = 10.dp)) {
                        ChatMessageBody(p.message, theme.text, theme.font(TextKind.Body))
                    }
                }
            } else SelectionContainer {
                Text(
                    if (p.spoken) "“${p.message}”" else p.message,
                    Modifier.clip(shape)
                        .background(if (p.mine) theme.primary else theme.surface)
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    style = theme.font(TextKind.Body).let { if (p.spoken) it.copy(fontStyle = FontStyle.Italic) else it },
                    color = if (p.mine) theme.onPrimary else theme.text,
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

/** The most photos one message takes, as the computer allows. */
private const val PHOTOS_PER_MESSAGE = 4

/**
 * A photo made small enough to send: its long side at most 2000 pixels, as a JPEG. The computer
 * scales pictures to that before any AI sees them, so nothing is lost.
 */
private fun shrinkPhoto(context: android.content.Context, uri: android.net.Uri): Pair<String, ByteArray>? = runCatching {
    val resolver = context.contentResolver
    val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
    resolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it, null, bounds) }
    val long = maxOf(bounds.outWidth, bounds.outHeight)
    if (long <= 0) return null
    var sample = 1
    while (long / (sample * 2) >= 2000) sample *= 2
    val decoded = resolver.openInputStream(uri)?.use {
        android.graphics.BitmapFactory.decodeStream(it, null, android.graphics.BitmapFactory.Options().apply { inSampleSize = sample })
    } ?: return null
    val scale = minOf(1f, 2000f / maxOf(decoded.width, decoded.height))
    val bitmap = if (scale < 1f) {
        android.graphics.Bitmap.createScaledBitmap(decoded, (decoded.width * scale).toInt(), (decoded.height * scale).toInt(), true)
    } else decoded
    val out = java.io.ByteArrayOutputStream()
    bitmap.compress(android.graphics.Bitmap.CompressFormat.JPEG, 85, out)
    val name = uri.lastPathSegment?.substringAfterLast('/')?.substringBeforeLast('.')?.takeIf { it.isNotBlank() } ?: "Photo"
    "$name.jpg" to out.toByteArray()
}.getOrNull()

/** Photos waiting to go with the next message, each with a button to take it out. */
@Composable
private fun PendingPhotos(photos: List<Pair<String, ByteArray>>, remove: (Pair<String, ByteArray>) -> Unit) {
    val theme = LocalTheme.current
    Row(
        Modifier.fillMaxWidth().background(theme.canvas).padding(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        photos.forEach { photo ->
            val image = remember(photo) {
                android.graphics.BitmapFactory.decodeByteArray(photo.second, 0, photo.second.size)?.asImageBitmap()
            }
            Box(Modifier.size(64.dp).clip(RoundedCornerShape(10.dp)).background(theme.surface)) {
                if (image != null) {
                    Image(image, photo.first, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                }
                Box(
                    Modifier.align(Alignment.TopEnd).padding(2.dp).size(22.dp).clip(CircleShape).background(theme.canvas),
                    contentAlignment = Alignment.Center,
                ) {
                    IconButton(Icons.Rounded.Close, "Remove ${photo.first}", theme.text) { remove(photo) }
                }
            }
        }
    }
}

/** A message's files: pictures as thumbnails from the computer, other files by name. */
@Composable
private fun Attachments(files: List<com.editr.android.data.Attachment>, chat: String?, mine: Boolean) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    Column(horizontalAlignment = if (mine) Alignment.End else Alignment.Start, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        files.forEach { file ->
            var image by remember(file.sha256) { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
            if (file.picture && chat != null) {
                LaunchedEffect(file.sha256) {
                    image = runCatching { model.thumbnail(chat, file.sha256) }.getOrNull()
                        ?.let { android.graphics.BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() }
                }
            }
            val shown = image
            if (shown != null) {
                Image(
                    shown, file.name,
                    Modifier.widthIn(max = 220.dp).clip(RoundedCornerShape(12.dp)),
                    contentScale = ContentScale.Fit,
                )
            } else {
                T((if (file.picture) "Picture: " else "File: ") + file.name, TextKind.Caption, color = theme.secondaryText)
            }
        }
    }
}
