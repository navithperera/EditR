package com.editr.android.ui

import com.editr.android.data.Computer
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.CenterFocusStrong
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Icon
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
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.unit.dp
import com.editr.android.data.Hit
import com.editr.android.data.MapNode
import com.editr.android.data.Note
import com.editr.android.net.Link
import com.editr.android.net.sha256Hex
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val typeLabels = mapOf("profile" to "Profile", "project" to "Projects", "knowledge" to "Knowledge", "journal" to "Journal")

private val atlasViews = listOf("orbit" to "Orbit", "canopy" to "Canopy", "clusters" to "Clusters", "map" to "Map", "list" to "List")

@Composable
fun AtlasScreen() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val insets = LocalInsets.current
    val notes by model.notes.collectAsState()
    val map by model.map.collectAsState()
    val atlas by model.atlas.collectAsState()
    val link by model.link.collectAsState()
    val device by model.device.collectAsState()
    val syncing by model.syncing.collectAsState()
    val syncedAt by model.syncedAt.collectAsState()
    var view by rememberSaveable { mutableStateOf(if (AtlasFilter.type != null) "list" else model.store.atlasView) }
    var type by rememberSaveable { mutableStateOf(AtlasFilter.type) }
    var query by rememberSaveable { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<Hit>?>(null) }
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    val settings by model.store.settings.collectAsState()
    val camera = remember(view) { AtlasView() }
    camera.reversed = settings.orbitReversed
    camera.momentum = when (settings.momentum) { "off" -> 0.0; "light" -> 0.15; "heavy" -> 1.0; else -> 0.5 }
    LaunchedEffect(Unit) { AtlasFilter.type = null }
    LaunchedEffect(view) { model.store.atlasView = view }
    LaunchedEffect(query, link) {
        if (query.isBlank()) { hits = null; return@LaunchedEffect }
        delay(300)
        hits = if (link == Link.Online) runCatching { model.search(query) }.getOrNull()
        else notes.filter { it.title.contains(query, true) || it.summary.contains(query, true) }
            .map { Hit(it.path, it.title, it.summary, null) }
    }
    val layout = when (view) {
        "orbit" -> AtlasLayout.Orbit
        "canopy" -> AtlasLayout.Canopy
        "clusters" -> AtlasLayout.Clusters
        else -> null
    }
    val graph = remember(notes, atlas, layout) { layout?.let { AtlasGraph(notes, atlas.links, it, atlas.sections) } }

    Column(Modifier.fillMaxSize().padding(top = insets.top + 12.dp)) {
        // Easy reach puts search and the view switcher just above the bottom bar.
        val reach = settings.easyReach
        val below = if (reach) 0.dp else insets.bottom
        val controls: @Composable () -> Unit = {
        Column(Modifier.padding(horizontal = 16.dp).padding(top = if (reach) 8.dp else 0.dp, bottom = if (reach) insets.bottom + 8.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            EField(query, { query = it }, "Search your memories", leading = Icons.Rounded.Search)
            if (hits == null) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ESegmented(atlasViews, view, { view = it; selected = null }, Modifier.weight(1f))
                    if (device.canWrite) {
                        Spacer(Modifier.width(6.dp))
                        IconButton(Icons.Rounded.Add, "Add a memory", theme.primary) { nav.go(Screen.Add()) }
                    }
                }
                T(
                    when {
                        syncing > 0 -> "Updating $syncing ${if (syncing == 1) "memory" else "memories"} from your ${Computer.word}…"
                        link == Link.Online -> "Up to date with your ${Computer.word}" + (layout?.let { " · " + it.hint } ?: if (view == "map") " · Tap a memory to see it" else "")
                        syncedAt > 0 -> "Offline · the copy from " + java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.MEDIUM, java.text.DateFormat.SHORT).format(java.util.Date(syncedAt))
                        else -> "Offline"
                    },
                    TextKind.Caption, color = theme.secondaryText, maxLines = 1,
                )
            }
        }
        }
        if (!reach) controls()
        Box(Modifier.weight(1f)) {
        val searching = hits
        when {
            searching != null -> LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 10.dp, bottom = below + 16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                item { Eyebrow(if (searching.isEmpty()) "Nothing found" else "${searching.size} found", Modifier.padding(start = 4.dp)) }
                items(searching, key = { it.path + it.snippet.hashCode() }) { hit ->
                    ECard(Modifier.fillMaxWidth(), onClick = { nav.go(Screen.Note(hit.path)) }) {
                        T(hit.title, TextKind.Headline)
                        if (hit.heading != null) T(hit.heading, TextKind.Caption, color = theme.secondaryText)
                        Spacer(Modifier.height(4.dp))
                        T(hit.snippet.replace(Regex("""_\([^)]*\)_"""), "").trim(), TextKind.Subheadline, color = theme.secondaryText, maxLines = 3)
                    }
                }
            }
            view == "list" -> AtlasList(notes, map, type, { type = it }, below) { nav.go(Screen.Note(it)) }
            notes.isEmpty() -> Empty("No memories yet", if (link == Link.Online) "Memories appear here once EditR on your ${Computer.word} has filed them." else "Connect to your ${Computer.word} once to keep a copy here.")
            else -> Box(Modifier.fillMaxSize().padding(bottom = below)) {
                if (graph != null) {
                    AtlasCanvas(graph, selected, theme.primary, camera) { selected = it }
                } else {
                    MindMap(map, atlas.links, selected, theme.primary, camera) { selected = it }
                }
                Row(Modifier.align(Alignment.TopEnd).padding(8.dp)) {
                    IconButton(Icons.Rounded.CenterFocusStrong, "Recentre") {
                        camera.coast?.cancel()
                        camera.zoom = 1.0; camera.panX = 0.0; camera.panY = 0.0
                    }
                }
                val note = selected?.let { s -> notes.firstOrNull { it.path == s } }
                if (note != null) {
                    ECard(
                        Modifier.align(Alignment.BottomCenter).padding(12.dp).fillMaxWidth(),
                        onClick = { nav.go(Screen.Note(note.path)) },
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(10.dp).clip(CircleShape).background(theme.kind(note.type)))
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f)) {
                                T(note.title, TextKind.Headline, maxLines = 1)
                                if (note.summary.isNotBlank()) T(note.summary, TextKind.Footnote, color = theme.secondaryText, maxLines = 2)
                            }
                            EButton("Open", { nav.go(Screen.Note(note.path)) }, kind = ButtonKind.Primary)
                        }
                    }
                }
            }
        }
        }
        if (reach) controls()
    }
}

/**
 * The readable outline, one page per kind of memory: swipe between All, Profile, Projects,
 * Knowledge and Journal, or tap a tab. All starts with the map's categories.
 */
@Composable
private fun AtlasList(
    notes: List<com.editr.android.data.NoteRow>,
    map: List<MapNode>,
    type: String?,
    setType: (String?) -> Unit,
    bottom: androidx.compose.ui.unit.Dp,
    open: (String) -> Unit,
) {
    val theme = LocalTheme.current
    val kinds = listOf<String?>(null) + typeLabels.keys
    val pager = androidx.compose.foundation.pager.rememberPagerState(kinds.indexOf(type).coerceAtLeast(0)) { kinds.size }
    val scope = rememberCoroutineScope()
    LaunchedEffect(pager.settledPage) { setType(kinds[pager.settledPage]) }
    Column(Modifier.fillMaxSize()) {
        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(kinds.size) { i ->
                val key = kinds[i]
                FilterChip(key?.let { typeLabels[it] } ?: "All", pager.targetPage == i, key?.let { theme.kind(it) }) {
                    scope.launch { pager.animateScrollToPage(i) }
                }
            }
        }
        androidx.compose.foundation.pager.HorizontalPager(pager, Modifier.fillMaxSize(), key = { it }) { page ->
            val kind = kinds[page]
            val shown = notes.filter { kind == null || it.type == kind }.sortedByDescending { it.updated }
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = bottom + 16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (kind == null && map.isNotEmpty()) {
                    item { Eyebrow("Categories", Modifier.padding(start = 4.dp)) }
                    items(map, key = { "map:" + it.name }) { node -> MapCard(node, open) }
                    item { Eyebrow("All memories", Modifier.padding(start = 4.dp, top = 8.dp)) }
                }
                if (shown.isEmpty()) item { Empty("No memories here yet", "") }
                items(shown, key = { it.path }) { note ->
                    ECard(Modifier.fillMaxWidth(), padding = 14.dp, onClick = { open(note.path) }) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(10.dp).clip(CircleShape).background(theme.kind(note.type)))
                            Spacer(Modifier.width(12.dp))
                            Column(Modifier.weight(1f)) {
                                T(note.title, TextKind.Headline, maxLines = 1)
                                if (note.summary.isNotBlank()) T(note.summary, TextKind.Footnote, color = theme.secondaryText, maxLines = 2)
                            }
                            Icon(Icons.Rounded.ChevronRight, null, tint = theme.secondaryText)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun FilterChip(label: String, on: Boolean, tint: androidx.compose.ui.graphics.Color? = null, onClick: () -> Unit) {
    val theme = LocalTheme.current
    Box(Modifier.clip(CircleShape).clickable(onClick = onClick)) {
        EChip(label, if (on) tint ?: theme.primary else null)
    }
}

@Composable
fun Empty(title: String, detail: String) {
    val theme = LocalTheme.current
    Column(Modifier.fillMaxWidth().padding(vertical = 40.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        // Retro's kingfisher marks a moment of orientation, as on the Mac.
        if (theme.style == Style.Retro) {
            PixelReader()
            Spacer(Modifier.height(12.dp))
        }
        T(title, TextKind.Headline)
        if (detail.isNotBlank()) {
            Spacer(Modifier.height(6.dp))
            T(detail, TextKind.Footnote, color = theme.secondaryText)
        }
    }
}

/** A category of the memory map, its branches and notes, opened in place. */
@Composable
private fun MapCard(node: MapNode, open: (String) -> Unit) {
    val theme = LocalTheme.current
    var expanded by rememberSaveable(node.name) { mutableStateOf(false) }
    ECard(Modifier.fillMaxWidth().animateContentSize(), padding = 0.dp) {
        Row(
            Modifier.fillMaxWidth().clickable { expanded = !expanded }.padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                T(node.name, TextKind.Headline)
                T(
                    listOfNotNull(
                        count(node.total, "note").takeIf { node.total > 0 },
                        count(node.statements, "statement").takeIf { node.statements > 0 },
                    ).ifEmpty { listOf("Empty") }.joinToString(" · "),
                    TextKind.Footnote, color = theme.secondaryText,
                )
            }
            Icon(Icons.Rounded.ExpandMore, null, tint = theme.secondaryText, modifier = Modifier.rotate(if (expanded) 180f else 0f))
        }
        if (expanded) Branch(node, 0, open)
    }
}

private fun count(n: Int, word: String) = "$n $word${if (n == 1) "" else "s"}"

@Composable
private fun Branch(node: MapNode, depth: Int, open: (String) -> Unit) {
    val theme = LocalTheme.current
    node.groups.forEach { g ->
        Divider()
        Row(
            Modifier.fillMaxWidth().clickable { open(g.path) }.padding(start = (16 + depth * 16).dp, end = 16.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(theme.kind(if (g.path.startsWith("profile")) "profile" else "knowledge")))
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                T(g.section, TextKind.Body, maxLines = 1)
                T(count(g.count, "statement") + " in " + g.path.substringAfterLast('/').removeSuffix(".md"), TextKind.Caption, color = theme.secondaryText)
            }
            Icon(Icons.Rounded.ChevronRight, null, tint = theme.secondaryText)
        }
    }
    node.notes.forEach { n ->
        Divider()
        Row(
            Modifier.fillMaxWidth().clickable { open(n.path) }.padding(start = (16 + depth * 16).dp, end = 16.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(theme.kind(n.kind)))
            Spacer(Modifier.width(10.dp))
            T(n.title, TextKind.Body, Modifier.weight(1f), maxLines = 1)
            Icon(Icons.Rounded.ChevronRight, null, tint = theme.secondaryText)
        }
    }
    node.children.forEach { child ->
        Divider()
        Eyebrow(child.name, Modifier.padding(start = (16 + depth * 16).dp, top = 12.dp, bottom = 2.dp))
        Branch(child, depth + 1, open)
    }
}

@Composable
fun NoteScreen(path: String) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val insets = LocalInsets.current
    val device by model.device.collectAsState()
    var note by remember { mutableStateOf<Note?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(path) {
        note = null
        runCatching { model.note(path) }.onSuccess { note = it }.onFailure { error = it.message }
    }
    val type = path.substringBefore('/').let { if (it == "projects") "project" else if (it == "journal") "journal" else if (it == "profile") "profile" else "knowledge" }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(insets.padding(12))) {
        val n = note
        when {
            n != null -> {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    EChip(typeLabels[type] ?: type, theme.kind(type))
                    Spacer(Modifier.width(8.dp))
                    if (n.detail == "brief") EChip("Brief")
                }
                Spacer(Modifier.height(10.dp))
                T(n.title, TextKind.LargeTitle)
                Eyebrow(path, Modifier.padding(top = 4.dp))
                Spacer(Modifier.height(18.dp))
                NoteBody(n.body)
                if (device.canWrite && n.detail != "brief") {
                    Spacer(Modifier.height(28.dp))
                    EButton("Suggest an Edit", { nav.go(Screen.Edit(path)) }, Modifier.fillMaxWidth(), icon = Icons.Rounded.Edit)
                }
            }
            error != null -> Empty("Couldn't open this memory", error ?: "")
            else -> Box(Modifier.fillMaxWidth().padding(40.dp), contentAlignment = Alignment.Center) { Busy() }
        }
    }
}

@Composable
fun EditScreen(path: String) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val insets = LocalInsets.current
    val device by model.device.collectAsState()
    val scope = rememberCoroutineScope()
    var original by remember { mutableStateOf<String?>(null) }
    var text by remember { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    LaunchedEffect(path) {
        val n = model.note(path)
        original = n.raw
        text = n.raw
    }
    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(insets.padding(12)), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        T(
            if (device.changes == "full") "Your edit is saved as soon as you save it." else "Your ${Computer.word} shows this edit in the Review Queue. Nothing changes until you approve it there.",
            TextKind.Footnote, color = theme.secondaryText,
        )
        EField(text, { text = it }, "", singleLine = false, mono = true, minLines = 12, modifier = Modifier.fillMaxWidth().heightIn(min = 320.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            EButton("Cancel", { nav.back() }, Modifier.weight(1f), icon = Icons.Rounded.Close)
            EButton(
                if (device.changes == "full") "Save" else "Send for Review",
                {
                    val base = original ?: return@EButton
                    saving = true
                    scope.launch {
                        try {
                            model.notice(model.saveNote(path, text, sha256Hex(base.toByteArray())))
                            nav.back()
                        } catch (e: Exception) {
                            model.notice(e.message ?: "Couldn't save.")
                        } finally {
                            saving = false
                        }
                    }
                },
                Modifier.weight(1f), ButtonKind.Primary, Icons.Rounded.Check, enabled = !saving && original != null && text != original,
            )
        }
    }
}

private val categories = listOf(
    Triple("profile", "About you", "Who you are: identity, work, skills, places, relationships."),
    Triple("preference", "A preference", "How you like AIs to behave, write and help."),
    Triple("project", "A project", "Something you're working on."),
    Triple("person", "A person", "Someone in your life."),
    Triple("knowledge", "A topic", "Anything else worth remembering."),
)

@Composable
fun AddMemoryScreen(start: String) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val insets = LocalInsets.current
    val scope = rememberCoroutineScope()
    var category by rememberSaveable { mutableStateOf(start) }
    var topic by rememberSaveable { mutableStateOf("") }
    var claim by rememberSaveable { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    val needsTopic = category in setOf("project", "person", "knowledge")
    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(insets.padding(12)), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        ESection("What is it about?") { EChoice(categories, category) { category = it } }
        if (needsTopic) {
            EField(topic, { topic = it }, when (category) { "project" -> "Project name"; "person" -> "Their name"; else -> "Topic" })
        }
        EField(claim, { claim = it }, "The memory, in a sentence", singleLine = false, minLines = 3, modifier = Modifier.fillMaxWidth())
        T(
            "EditR on your ${Computer.word} files it in the right note, skips it if it's already there, and records that it came from your phone.",
            TextKind.Footnote, color = theme.secondaryText,
        )
        EButton(
            "Add", {
                sending = true
                scope.launch {
                    try {
                        model.notice(model.addMemory(category, topic.trim(), claim.trim()))
                        nav.back()
                    } catch (e: Exception) {
                        model.notice(e.message ?: "Couldn't add it.")
                    } finally {
                        sending = false
                    }
                }
            },
            Modifier.fillMaxWidth(), ButtonKind.Primary, Icons.Rounded.Add,
            enabled = !sending && claim.isNotBlank() && (!needsTopic || topic.isNotBlank()),
        )
    }
}

@Composable
fun ReviewScreen() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val insets = LocalInsets.current
    val proposals by model.proposals.collectAsState()
    val device by model.device.collectAsState()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.padding(12), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            T(
                if (device.approve) "Changes from your AIs and this phone that wait for you. Approve or reject them here or on your ${Computer.word}."
                else "Your suggestions from this phone that wait for approval on your ${Computer.word}.",
                TextKind.Footnote, color = theme.secondaryText,
            )
        }
        if (proposals.isEmpty()) item { Empty("All caught up", "Nothing waits for review.") }
        items(proposals, key = { it.id }) { p ->
            ECard(Modifier.fillMaxWidth()) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Avatar(if (p.source == "phone") "You" else p.source, 28.dp)
                    Spacer(Modifier.width(10.dp))
                    Column(Modifier.weight(1f)) {
                        T(p.title ?: p.target.substringAfterLast('/').removeSuffix(".md"), TextKind.Headline)
                        T("${p.source} · ${p.target}", TextKind.Caption, color = theme.secondaryText, maxLines = 1)
                    }
                }
                if (p.reason.isNotBlank()) {
                    Spacer(Modifier.height(8.dp))
                    T(p.reason, TextKind.Subheadline, color = theme.secondaryText, maxLines = 4)
                }
                if (device.approve) {
                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        EButton("Reject", { model.launch { model.review(p.id, false) } }, Modifier.weight(1f))
                        EButton("Approve", { model.launch { model.review(p.id, true) } }, Modifier.weight(1f), ButtonKind.Primary)
                    }
                }
            }
        }
    }
}
