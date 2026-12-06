package com.editr.android.ui

import com.editr.android.data.Computer
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Lightbulb
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.editr.android.data.PermissionRequest
import com.editr.android.net.Keys
import kotlinx.coroutines.delay

@Composable
fun RequestsScreen() {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val insets = LocalInsets.current
    val requests by model.requests.collectAsState()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.padding(12), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            T(
                "When Claude Code, Codex or Antigravity would ask you to approve a command or file change, the request comes here. " +
                    "If nobody answers in time, the app asks you itself.",
                TextKind.Footnote, color = theme.secondaryText,
            )
        }
        if (requests.isEmpty()) item { Empty("Nothing is waiting", "Turn on requests for each AI app on your ${Computer.word} in Settings › Connected AIs.") }
        items(requests, key = { it.id }) { RequestCard(it) }
    }
}

private fun appKey(app: String) = when (app) {
    "claude" -> "Claude"
    "codex" -> "Codex"
    "antigravity" -> "Antigravity"
    else -> app
}

/** A request, drawn like a system notification: who asks, a countdown, the exact command and the answers. */
@Composable
fun RequestCard(r: PermissionRequest, compact: Boolean = false, more: Int = 0) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val nav = LocalNav.current
    val activity = LocalActivity.current
    val haze = LocalHaze.current
    val device by model.device.collectAsState()
    var expanded by remember(r.id) { mutableStateOf(false) }
    var denying by remember(r.id) { mutableStateOf(false) }
    var note by remember(r.id) { mutableStateOf("") }
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(r.id) { while (true) { now = System.currentTimeMillis(); delay(500) } }
    val total = ((r.deadline?.toEpochMilli() ?: now) - (r.received?.toEpochMilli() ?: now)).coerceAtLeast(1)
    val left = ((r.deadline?.toEpochMilli() ?: now) - now).coerceAtLeast(0)
    val lines = r.detail.lines()
    val long = lines.size > 6 || r.detail.length > 400
    val shape = RoundedCornerShape(theme.containerRadius)

    fun answer(allow: Boolean) {
        val signature = runCatching { Keys.answerSignature() }.getOrElse {
            model.notice("This phone's answer key is missing. Pair it again.")
            return
        }
        activity.confirm(
            if (allow) "Allow ${r.appName}?" else "Deny ${r.appName}?", r.title, signature,
            onDone = { unlocked -> model.launch { model.answer(r.id, allow, if (allow) "" else note.trim(), unlocked) } },
            onFail = { model.notice(it) },
        )
    }

    Column(
        Modifier.fillMaxWidth()
            .then(if (theme.isNative) Modifier.glass(haze, theme, shape) else Modifier.clip(shape).background(theme.surfaceHigh))
            .clickable(enabled = compact) { nav.go(Screen.Requests) }
            .padding(16.dp)
            .animateContentSize(),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Avatar(appKey(r.app), 36.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                T(r.appName, TextKind.Headline)
                T(r.title, TextKind.Subheadline, color = theme.secondaryText, maxLines = 2)
            }
            Countdown(left.toFloat() / total, (left / 1000).toInt())
        }
        Spacer(Modifier.height(12.dp))
        Box(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(theme.controlRadius)).background(theme.canvas.copy(alpha = if (theme.isNative) 0.7f else 1f))
                .padding(12.dp),
        ) {
            Text(
                if (expanded || !long || compact && false) r.detail else lines.take(6).joinToString("\n").take(400) + "…",
                style = theme.mono, color = theme.text, maxLines = if (compact) 4 else Int.MAX_VALUE,
            )
        }
        if (long && !compact) {
            EButton(if (expanded) "Show Less" else "Show All", { expanded = !expanded }, kind = ButtonKind.Plain)
        }
        if (r.cwd.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.Folder, null, tint = theme.secondaryText, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                T(r.cwd, TextKind.Caption, color = theme.secondaryText, maxLines = 1)
            }
        }
        if (!compact) {
            when {
                r.explanation != null -> {
                    Spacer(Modifier.height(12.dp))
                    ECard(Modifier.fillMaxWidth(), accented = true, padding = 12.dp) {
                        Row {
                            Icon(Icons.Rounded.Lightbulb, null, tint = theme.primary, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            T(r.explanation, TextKind.Callout, color = theme.onPrimaryContainer)
                        }
                        Spacer(Modifier.height(6.dp))
                        T("Explained by an AI. It may be wrong: the command above is what will run.", TextKind.Caption, color = theme.secondaryText)
                    }
                }
                r.explaining -> Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(Modifier.size(16.dp), color = theme.primary, strokeWidth = 2.dp)
                    Spacer(Modifier.width(8.dp))
                    T("Explaining in plain words…", TextKind.Footnote, color = theme.secondaryText)
                }
            }
        }
        if (denying && !compact) {
            Spacer(Modifier.height(12.dp))
            EField(note, { note = it }, "Note to ${r.appName} (optional), such as “use a temporary folder”", singleLine = false)
        }
        Spacer(Modifier.height(14.dp))
        if (device.canAnswer) {
            if (compact) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    EButton("Deny", { answer(false) }, Modifier.weight(1f))
                    EButton("Allow", { answer(true) }, Modifier.weight(1f), ButtonKind.Primary)
                }
                if (more > 0) T("and $more more", TextKind.Caption, Modifier.padding(top = 8.dp), color = theme.secondaryText)
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (r.explanation == null && !r.explaining) {
                        EButton("Explain", { model.launch { model.explain(r.id) } }, Modifier.weight(1f), ButtonKind.Plain, Icons.Rounded.Lightbulb)
                    }
                    EButton("Dismiss", { model.launch { model.dismiss(r.id) } }, Modifier.weight(1f), ButtonKind.Plain)
                }
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    EButton(if (denying) "Deny with Note" else "Deny", { if (denying) answer(false) else denying = true }, Modifier.weight(1f), ButtonKind.Danger)
                    EButton("Allow", { answer(true) }, Modifier.weight(1f), ButtonKind.Primary)
                }
                T(
                    "Dismiss hands the request back to ${r.appName}, which asks you itself. Allow and Deny need your fingerprint, face or screen lock.",
                    TextKind.Caption, Modifier.padding(top = 10.dp), color = theme.secondaryText,
                )
            }
        } else {
            T("Answer on your ${Computer.word}. Answering from this phone is off in Settings › Devices.", TextKind.Footnote, color = theme.secondaryText)
            if (!compact && r.explanation == null && !r.explaining && device.requests != "off") {
                EButton("Explain", { model.launch { model.explain(r.id) } }, kind = ButtonKind.Plain, icon = Icons.Rounded.Lightbulb)
            }
        }
    }
}

@Composable
private fun Countdown(fraction: Float, seconds: Int) {
    val theme = LocalTheme.current
    val color = if (fraction < 0.25f) theme.danger else theme.primary
    Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(36.dp)) {
            drawArc(theme.hairline, 0f, 360f, false, style = Stroke(3.dp.toPx()))
            drawArc(color, -90f, 360f * fraction.coerceIn(0f, 1f), false, style = Stroke(3.dp.toPx(), cap = StrokeCap.Round))
        }
        Text(
            if (seconds >= 60) "${seconds / 60}m" else "$seconds",
            style = theme.font(TextKind.Caption, FontWeight.SemiBold), color = theme.text,
        )
    }
}
