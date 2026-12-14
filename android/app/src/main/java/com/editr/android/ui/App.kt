package com.editr.android.ui

import com.editr.android.data.Computer
import androidx.activity.BackEventCompat
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Forum
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Hub
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.editr.android.AppModel
import com.editr.android.MainActivity
import com.editr.android.net.Link
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.hazeSource
import dev.chrisbanes.haze.rememberHazeState
import kotlinx.coroutines.delay

/** Where the app is. Home, Atlas and Chat are the three places, as on the Mac. */
sealed interface Screen {
    data object Home : Screen
    data object Atlas : Screen
    data object Chat : Screen
    data class Note(val path: String) : Screen
    data class Edit(val path: String) : Screen
    data class Add(val category: String = "knowledge") : Screen
    data class Room(val id: String) : Screen
    data class Saved(val id: String) : Screen
    data object Requests : Screen
    data object Review : Screen
    data object Settings : Screen
}

/** Home, Atlas and Chat: the three places, side by side as swipeable pages. */
val places = listOf(Screen.Home, Screen.Atlas, Screen.Chat)

class Nav {
    val stack = mutableStateListOf<Screen>(Screen.Home)
    val top: Screen get() = stack.last()
    val place: Screen get() = stack.first()
    fun go(s: Screen) { stack.add(s) }
    fun place(s: Screen) { stack.clear(); stack.add(s) }
    /** Back goes one screen back, then from Atlas or Chat to Home; only Home leaves the app. */
    val canBack: Boolean get() = stack.size > 1 || place != Screen.Home
    fun back(): Boolean = when {
        stack.size > 1 -> { stack.removeAt(stack.lastIndex); true }
        place != Screen.Home -> { place(Screen.Home); true }
        else -> false
    }
}

val LocalNav = staticCompositionLocalOf { Nav() }
val LocalModel = staticCompositionLocalOf<AppModel> { error("No model") }
val LocalActivity = staticCompositionLocalOf<MainActivity> { error("No activity") }
val LocalHaze = staticCompositionLocalOf<HazeState?> { null }

/** Space a screen leaves for the bars drawn over it. */
data class Insets(val top: androidx.compose.ui.unit.Dp, val bottom: androidx.compose.ui.unit.Dp) {
    fun padding(extraTop: Int = 8) = PaddingValues(start = 16.dp, end = 16.dp, top = top + extraTop.dp, bottom = bottom + 16.dp)
}
val LocalInsets = staticCompositionLocalOf { Insets(0.dp, 0.dp) }

@Composable
fun App(model: AppModel, activity: MainActivity) {
    val theme = LocalTheme.current
    val mac by model.store.mac.collectAsState()
    val locked by activity.locked
    val nav = remember { Nav() }
    val haze = rememberHazeState()
    val pairLink by activity.pairLink

    androidx.compose.runtime.CompositionLocalProvider(
        LocalNav provides nav, LocalModel provides model, LocalActivity provides activity, LocalHaze provides haze,
    ) {
        LocalNetworkAccess()
        Box(Modifier.fillMaxSize().background(theme.canvas)) {
            when {
                locked -> LockScreen { activity.unlock() }
                mac == null || pairLink != null -> PairScreen(pairLink) { activity.pairLink.value = null }
                else -> Shell(model, activity, nav, haze)
            }
        }
    }
}

/** Android 17 asks before an app reaches devices on the local network; EditR needs it for your Mac. */
@Composable
private fun LocalNetworkAccess() {
    if (android.os.Build.VERSION.SDK_INT < 37) return
    val context = androidx.compose.ui.platform.LocalContext.current
    val model = LocalModel.current
    val ask = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) model.companion.stop().also { if (model.store.mac.value != null) model.companion.start() }
        else model.notice("EditR can't reach your ${Computer.word} without access to devices on your local network.")
    }
    LaunchedEffect(Unit) {
        val permission = android.Manifest.permission.ACCESS_LOCAL_NETWORK
        if (androidx.core.content.ContextCompat.checkSelfPermission(context, permission) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            ask.launch(permission)
        }
    }
}

@Composable
private fun Shell(model: AppModel, activity: MainActivity, nav: Nav, haze: HazeState) {
    val theme = LocalTheme.current
    val requests by model.requests.collectAsState()
    val device by model.device.collectAsState()
    val settings by model.store.settings.collectAsState()
    val open by activity.openScreen
    val status = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val navBar = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val screenHeight = androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp.dp
    val top = nav.top
    val inPlace = nav.stack.size == 1
    val pager = rememberPagerState(places.indexOf(nav.place).coerceAtLeast(0)) { places.size }

    // The tab bar and links move the pages; a swipe that settles on a page makes it the place.
    LaunchedEffect(nav.place) {
        val i = places.indexOf(nav.place)
        if (i >= 0 && pager.currentPage != i) pager.animateScrollToPage(i)
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.collect { i ->
            if (nav.stack.size == 1 && nav.place != places[i]) nav.place(places[i])
        }
    }

    // Predictive back: while the gesture is held, the screen shrinks towards the edge it came
    // from and shows where back leads; letting go goes back, sliding away cancels.
    var backProgress by remember { mutableFloatStateOf(0f) }
    var fromLeft by remember { mutableStateOf(true) }
    PredictiveBackHandler(enabled = nav.canBack) { events ->
        try {
            events.collect { e ->
                backProgress = e.progress
                fromLeft = e.swipeEdge == BackEventCompat.EDGE_LEFT
            }
            nav.back()
        } finally {
            backProgress = 0f
        }
    }
    LaunchedEffect(open) {
        val (screen, id) = open ?: return@LaunchedEffect
        when (screen) {
            "requests" -> nav.go(Screen.Requests)
            "chat" -> { nav.place(Screen.Chat); if (id.isNotEmpty()) nav.go(Screen.Room(id)) }
            else -> nav.place(Screen.Home)
        }
        activity.openScreen.value = null
    }
    LaunchedEffect(Unit) { model.notices.collect { message -> Toasts.show(message) } }

    // Easy reach: on Home, Atlas and Chat a tall header pushes content towards your thumb.
    val reach = settings.easyReach && inPlace
    val barHeight = if (reach) (screenHeight * 0.26f).coerceAtLeast(120.dp) else 58.dp
    val tabHeight = if (inPlace) 84.dp else 0.dp
    androidx.compose.runtime.CompositionLocalProvider(LocalInsets provides Insets(status + barHeight, navBar + tabHeight)) {
        Box(Modifier.fillMaxSize()) {
            Box(Modifier.fillMaxSize().hazeSource(haze)) {
                // The places, under any screen opened from them.
                HorizontalPager(
                    pager, Modifier.fillMaxSize().then(if (inPlace) Modifier.backPeek(backProgress, fromLeft) else Modifier),
                    beyondViewportPageCount = 1, key = { it },
                ) { page ->
                    when (places[page]) {
                        Screen.Home -> HomeScreen()
                        Screen.Atlas -> AtlasScreen()
                        else -> ChatList()
                    }
                }
                if (!inPlace) {
                    // While back is held, the screen underneath is the one back leads to.
                    val under = nav.stack.getOrNull(nav.stack.size - 2)?.takeIf { backProgress > 0f && nav.stack.size > 2 }
                    if (under != null) {
                        Box(Modifier.fillMaxSize().background(theme.canvas)) { ScreenContent(under) }
                    }
                    AnimatedContent(
                        nav.stack.size to top,
                        transitionSpec = {
                            val forward = targetState.first >= initialState.first
                            (slideInHorizontally { if (forward) it / 3 else -it / 3 } + fadeIn()) togetherWith
                                (slideOutHorizontally { if (forward) -it / 4 else it / 4 } + fadeOut())
                        },
                        modifier = Modifier.fillMaxSize().backPeek(backProgress, fromLeft),
                        label = "screen",
                    ) { (_, screen) ->
                        Box(Modifier.fillMaxSize().background(theme.canvas)) { ScreenContent(screen) }
                    }
                }
            }
            TopBar(nav, status, barHeight, haze, requests.count { !it.dismissed }, device.requests != "off", reach)
            if (inPlace) TabBar(nav, pager.targetPage, navBar, haze, Modifier.align(Alignment.BottomCenter))
            // Requests sit on top of every screen until answered or dismissed, as on the Mac.
            val waiting = requests.filter { !it.dismissed }
            AnimatedVisibility(
                visible = waiting.isNotEmpty() && top !is Screen.Requests && device.requests != "off",
                enter = slideInVertically { -it } + fadeIn(), exit = slideOutVertically { -it } + fadeOut(),
                modifier = Modifier.align(Alignment.TopCenter).padding(top = status + barHeight + 4.dp, start = 12.dp, end = 12.dp),
            ) {
                waiting.firstOrNull()?.let { RequestCard(it, compact = true, more = waiting.size - 1) }
            }
            Toasts.Host(Modifier.align(Alignment.BottomCenter).padding(bottom = navBar + tabHeight + 12.dp))
        }
    }
}

@Composable
private fun ScreenContent(screen: Screen) {
    when (screen) {
        Screen.Home -> HomeScreen()
        Screen.Atlas -> AtlasScreen()
        Screen.Chat -> ChatList()
        is Screen.Note -> NoteScreen(screen.path)
        is Screen.Edit -> EditScreen(screen.path)
        is Screen.Add -> AddMemoryScreen(screen.category)
        is Screen.Room -> RoomScreen(screen.id)
        is Screen.Saved -> SavedChatScreen(screen.id)
        Screen.Requests -> RequestsScreen()
        Screen.Review -> ReviewScreen()
        Screen.Settings -> SettingsScreen()
    }
}

/** The predictive back look: the screen shrinks, slides towards the gesture's edge and rounds. */
private fun Modifier.backPeek(progress: Float, fromLeft: Boolean) = graphicsLayer {
    if (progress <= 0f) return@graphicsLayer
    val scale = 1f - 0.1f * progress
    scaleX = scale
    scaleY = scale
    translationX = (if (fromLeft) 1f else -1f) * 28.dp.toPx() * progress
    shape = RoundedCornerShape(32.dp * progress)
    clip = true
}

@Composable
private fun TopBar(nav: Nav, status: androidx.compose.ui.unit.Dp, height: androidx.compose.ui.unit.Dp, haze: HazeState, waiting: Int, showRequests: Boolean, reach: Boolean) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val link by model.link.collectAsState()
    val top = nav.top
    val title = when (top) {
        Screen.Home -> "Home"
        Screen.Atlas -> "Atlas"
        Screen.Chat -> "Chat"
        Screen.Requests -> "Permission requests"
        Screen.Review -> "Waiting for review"
        Screen.Settings -> "Settings"
        is Screen.Add -> "Add a memory"
        is Screen.Edit -> "Suggest an edit"
        else -> ""
    }
    // Native: a floating Liquid Glass pill under the status bar, like the bottom bar. Folio and
    // Bloom: a solid bar from the top edge.
    val pill = theme.isNative
    Column(Modifier.fillMaxWidth().then(if (pill) Modifier else Modifier.background(theme.canvas))) {
        Spacer(Modifier.height(status))
        Row(
            Modifier.fillMaxWidth().height(height).padding(bottom = if (reach) 10.dp else 0.dp),
            verticalAlignment = if (reach) Alignment.Bottom else Alignment.CenterVertically,
        ) {
        Row(
            Modifier.fillMaxWidth()
                .then(
                    if (pill) Modifier.padding(horizontal = 12.dp).height(52.dp).glass(haze, theme, RoundedCornerShape(999.dp)).padding(horizontal = 4.dp)
                    else Modifier.padding(horizontal = 8.dp),
                ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (nav.stack.size > 1) {
                IconButton(Icons.AutoMirrored.Rounded.ArrowBack, "Back") { nav.back() }
            } else {
                Spacer(Modifier.width(8.dp))
            }
            Text(
                title, Modifier.weight(1f).padding(start = 4.dp),
                style = theme.font(if (reach) TextKind.LargeTitle else if (nav.stack.size > 1) TextKind.Title3 else TextKind.Title2), color = theme.text, maxLines = 1,
            )
            LinkDot(link)
            if (showRequests && top !is Screen.Requests) {
                Box {
                    IconButton(Icons.Rounded.Shield, "Permission requests") { nav.go(Screen.Requests) }
                    if (waiting > 0) {
                        Box(
                            Modifier.align(Alignment.TopEnd).padding(6.dp).size(16.dp).clip(CircleShape).background(theme.danger),
                            contentAlignment = Alignment.Center,
                        ) { Text("$waiting", style = theme.font(TextKind.Caption, FontWeight.Bold), color = Color.White) }
                    }
                }
            }
            if (top !is Screen.Settings) IconButton(Icons.Rounded.Settings, "Settings") { nav.go(Screen.Settings) }
        }
        }
        if (theme.ruled) Box(Modifier.fillMaxWidth().height(1.dp).background(theme.hairline))
    }
}

@Composable
private fun LinkDot(link: Link) {
    val theme = LocalTheme.current
    val (color, label) = when (link) {
        Link.Online -> theme.positive to "Connected"
        Link.Connecting -> theme.tertiary to "Connecting"
        else -> theme.secondaryText to "Offline"
    }
    Row(Modifier.padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(color))
        Spacer(Modifier.width(6.dp))
        Text(label, style = theme.font(TextKind.Caption), color = theme.secondaryText)
    }
}

@Composable
fun IconButton(icon: ImageVector, label: String, tint: Color? = null, onClick: () -> Unit) {
    val theme = LocalTheme.current
    Box(Modifier.size(44.dp).clip(CircleShape).clickable(onClickLabel = label, onClick = onClick), contentAlignment = Alignment.Center) {
        Icon(icon, label, tint = tint ?: theme.text, modifier = Modifier.size(24.dp))
    }
}

/** Home, Atlas and Chat: a floating glass capsule (Native), a hairline bar (Folio and Retro) or Material's bar (Bloom). */
@Composable
private fun TabBar(nav: Nav, page: Int, navBar: androidx.compose.ui.unit.Dp, haze: HazeState, modifier: Modifier) {
    val theme = LocalTheme.current
    val items = listOf(
        Triple(Screen.Home, "Home", Icons.Rounded.Home),
        Triple(Screen.Atlas, "Atlas", Icons.Rounded.Hub),
        Triple(Screen.Chat, "Chat", Icons.Rounded.Forum),
    )
    // Slide across the bar: the highlight follows the finger and the place under it opens on
    // release, as with the Mac's switch. The highlight also follows a swipe between pages.
    var sliding by remember { mutableStateOf<Int?>(null) }
    val haptics = androidx.compose.ui.platform.LocalHapticFeedback.current
    val slide = Modifier.pointerInput(Unit) {
        fun at(x: Float) = (x / size.width * places.size).toInt().coerceIn(places.indices)
        fun move(i: Int) {
            if (sliding != i) haptics.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.SegmentFrequentTick)
            sliding = i
        }
        detectHorizontalDragGestures(
            onDragStart = { move(at(it.x)) },
            onDragEnd = { sliding?.let { nav.place(places[it]) }; sliding = null },
            onDragCancel = { sliding = null },
        ) { change, _ ->
            change.consume()
            move(at(change.position.x))
        }
    }
    val current = places[(sliding ?: page).coerceIn(places.indices)]
    when (theme.style) {
        Style.Native -> Row(
            modifier.padding(bottom = navBar + 12.dp).widthIn(max = 340.dp).fillMaxWidth().padding(horizontal = 24.dp)
                .glass(haze, theme, RoundedCornerShape(999.dp)).then(slide).padding(5.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            items.forEach { (screen, label, icon) ->
                val on = current == screen
                Column(
                    Modifier.weight(1f).clip(RoundedCornerShape(999.dp))
                        .background(if (on) theme.primary.copy(alpha = 0.16f) else Color.Transparent)
                        .clickable { nav.place(screen) }.padding(vertical = 7.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(icon, null, tint = if (on) theme.primary else theme.text, modifier = Modifier.size(22.dp))
                    Text(label, style = theme.font(TextKind.Caption, FontWeight.SemiBold), color = if (on) theme.primary else theme.text)
                }
            }
        }
        // Folio and Retro: a ruled bar. Retro marks the place with a square block of its action colour.
        Style.Folio, Style.Retro -> Column(modifier.fillMaxWidth().background(theme.canvas)) {
            Box(Modifier.fillMaxWidth().height(1.dp).background(theme.hairline))
            Row(Modifier.fillMaxWidth().padding(bottom = navBar).height(64.dp).then(slide)) {
                items.forEach { (screen, label, icon) ->
                    val on = current == screen
                    Column(
                        Modifier.weight(1f).clickable { nav.place(screen) }.padding(top = 10.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Icon(icon, null, tint = if (on) theme.primary else theme.secondaryText, modifier = Modifier.size(22.dp))
                        Text(label, style = theme.font(TextKind.Caption, if (on) FontWeight.SemiBold else FontWeight.Normal), color = if (on) theme.text else theme.secondaryText)
                        Spacer(Modifier.height(4.dp))
                        Box(
                            Modifier.width(if (theme.style == Style.Retro) 8.dp else 24.dp).height(if (theme.style == Style.Retro) 4.dp else 2.dp)
                                .background(if (on) theme.primary else Color.Transparent),
                        )
                    }
                }
            }
        }
        Style.Bloom -> Row(
            modifier.fillMaxWidth().background(theme.surface).padding(bottom = navBar).height(80.dp).then(slide),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            items.forEach { (screen, label, icon) ->
                val on = current == screen
                Column(Modifier.weight(1f).clickable { nav.place(screen) }, horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(
                        Modifier.clip(RoundedCornerShape(999.dp)).background(if (on) theme.secondaryContainer else Color.Transparent)
                            .padding(horizontal = 20.dp, vertical = 4.dp),
                    ) { Icon(icon, null, tint = if (on) theme.onPrimaryContainer else theme.secondaryText) }
                    Spacer(Modifier.height(4.dp))
                    Text(label, style = theme.font(TextKind.Caption, if (on) FontWeight.Bold else FontWeight.Medium), color = if (on) theme.text else theme.secondaryText)
                }
            }
        }
    }
}

@Composable
private fun LockScreen(unlock: () -> Unit) {
    val theme = LocalTheme.current
    LaunchedEffect(Unit) { unlock() }
    Column(
        Modifier.fillMaxSize().background(theme.canvas).padding(32.dp),
        verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(Icons.Rounded.Lock, null, tint = theme.primary, modifier = Modifier.size(48.dp))
        Spacer(Modifier.height(16.dp))
        T("EditR is locked", TextKind.Title2)
        Spacer(Modifier.height(8.dp))
        T("Unlock with your fingerprint, face or screen lock.", TextKind.Callout, color = theme.secondaryText)
        Spacer(Modifier.height(24.dp))
        EButton("Unlock", unlock, kind = ButtonKind.Primary)
    }
}

/** Short messages at the bottom of the screen. */
object Toasts {
    private val messages = mutableStateListOf<String>()
    fun show(text: String) { messages.add(text) }

    @Composable
    fun Host(modifier: Modifier) {
        val theme = LocalTheme.current
        val current = messages.firstOrNull()
        LaunchedEffect(current) {
            if (current != null) {
                delay(3_500)
                messages.remove(current)
            }
        }
        AnimatedVisibility(current != null, modifier, enter = fadeIn() + slideInVertically { it }, exit = fadeOut()) {
            Box(
                Modifier.padding(horizontal = 24.dp).clip(RoundedCornerShape(16.dp)).background(theme.text.copy(alpha = 0.92f))
                    .border(0.5.dp, theme.hairline, RoundedCornerShape(16.dp)).padding(horizontal = 16.dp, vertical = 12.dp),
            ) { Text(current ?: "", style = theme.font(TextKind.Callout), color = theme.canvas) }
        }
    }
}
