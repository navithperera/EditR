package com.editr.android.ui

import android.graphics.BitmapFactory
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Mouse
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import com.editr.android.data.ChatSummary
import com.editr.android.data.ComputerApproval
import com.editr.android.data.Computer
import com.editr.android.net.Keys
import com.editr.android.net.Link
import java.util.Base64

/**
 * Computer Use on the Mac, from the phone: the chat's mode, what the AI is doing now and its
 * latest steps, Pause and Stop, and any approval waiting, with its screenshot. Allow and Deny need
 * the phone's fingerprint or face.
 */
@Composable
fun ComputerPanel(chat: ChatSummary) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val device by model.device.collectAsState()
    val state by model.computer.collectAsState()
    val link by model.link.collectAsState()
    var showSteps by remember(chat.id) { mutableStateOf(false) }
    val control = device.canControlComputer
    val online = link == Link.Online
    LaunchedEffect(chat.id, link, device.computer, chat.members.size) {
        if (online) runCatching { model.loadComputer(chat.id) }
    }
    val modes = if (state.chat == chat.id) state.modes else emptyList()
    val on = chat.computerUse != "off"
    val here = chat.id in state.active

    ECard(Modifier.fillMaxWidth().animateContentSize(), border = if (state.approval != null) theme.primary else null) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.Mouse, null, tint = if (on) theme.primary else theme.secondaryText, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            T("Computer Use", TextKind.Headline, Modifier.weight(1f))
            EChip(modes.firstOrNull { it.id == chat.computerUse }?.title ?: if (on) "On" else "Off", if (on) theme.primary else null)
        }
        if (control && modes.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                modes.forEach { mode ->
                    val chosen = mode.id == chat.computerUse
                    EChip(
                        mode.title, if (chosen) theme.primary else null,
                        Modifier.clip(RoundedCornerShape(999.dp)).clickable(enabled = online && !chosen) {
                            val problem = mode.problem
                            if (problem != null) model.notice(problem)
                            else model.launch {
                                runCatching { model.setComputerMode(chat.id, mode.id) }
                                    .onFailure { model.notice(it.message ?: "Couldn't change Computer Use.") }
                            }
                        }.alpha(if (mode.problem != null) 0.45f else 1f),
                    )
                }
            }
            modes.firstOrNull { it.id == chat.computerUse }?.let {
                Spacer(Modifier.height(6.dp))
                T(it.detail, TextKind.Caption, color = theme.secondaryText)
            }
        }
        Spacer(Modifier.height(10.dp))
        T(status(state.busy && here, state.paused, state.acting, state.stopReason, on, control), TextKind.Subheadline,
            color = if (state.busy && here) theme.primary else theme.secondaryText)
        if (state.steps.isNotEmpty() && (here || on)) {
            Spacer(Modifier.height(6.dp))
            val steps = if (showSteps) state.steps else state.steps.takeLast(2)
            steps.forEach { T("· $it", TextKind.Caption, color = theme.secondaryText, maxLines = if (showSteps) 4 else 1) }
            if (state.steps.size > 2) {
                T(if (showSteps) "Fewer steps" else "All ${state.steps.size} latest steps", TextKind.Caption,
                    Modifier.clickable { showSteps = !showSteps }.heightIn(min = 32.dp), color = theme.primary)
            }
        }
        if (state.busy) {
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (control) {
                    EButton(
                        if (state.paused) "Resume" else "Pause",
                        { model.launch { runCatching { model.computerAction(if (state.paused) "resume" else "pause") } } },
                        icon = if (state.paused) Icons.Rounded.PlayArrow else Icons.Rounded.Pause, enabled = online,
                    )
                }
                EButton(
                    "Stop",
                    { model.launch { runCatching { model.computerAction("stop") }.onFailure { model.notice(it.message ?: "Couldn't stop.") } } },
                    kind = ButtonKind.Danger, icon = Icons.Rounded.Stop, enabled = online,
                )
            }
        }
        state.approval?.let { approval ->
            if (control) {
                Spacer(Modifier.height(12.dp))
                ApprovalCard(approval)
            }
        }
        if (on && control && !state.busy) {
            Spacer(Modifier.height(6.dp))
            T("Send a task below. While it works, what you send or say reaches the AI at its next step.", TextKind.Caption,
                color = theme.secondaryText)
        }
    }
}

private fun status(working: Boolean, paused: Boolean, acting: String?, stopReason: String?, on: Boolean, control: Boolean): String = when {
    working && paused -> "Paused. Resume when you're ready, or Stop."
    working -> acting ?: "Working…"
    stopReason != null && on -> "Stopped: $stopReason"
    on -> "Ready. Ask for something in this chat and an AI will use your ${Computer.word}."
    control -> "Off. Choose a mode to let this chat's AIs use your ${Computer.word}."
    else -> "Off for this chat."
}

@Composable
private fun ApprovalCard(a: ComputerApproval) {
    val theme = LocalTheme.current
    val model = LocalModel.current
    val activity = LocalActivity.current
    val picture = remember(a.id) {
        a.picture?.let { runCatching { Base64.getDecoder().decode(it) }.getOrNull() }
            ?.let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() }
    }

    fun answer(reply: String) {
        val signature = runCatching { Keys.answerSignature() }.getOrElse {
            model.notice("This phone's answer key is missing. Pair it again.")
            return
        }
        activity.confirm(
            if (reply == "deny") "Deny?" else a.title, a.step, signature,
            onDone = { unlocked ->
                model.launch {
                    runCatching { model.answerComputer(a.id, reply, unlocked) }
                        .onFailure { model.notice(it.message ?: "Couldn't answer.") }
                }
            },
            onFail = { model.notice(it) },
        )
    }

    Column {
        T(a.title, TextKind.Headline)
        Spacer(Modifier.height(4.dp))
        T(a.step, TextKind.Callout)
        Spacer(Modifier.height(4.dp))
        T(a.message, TextKind.Footnote, color = theme.secondaryText)
        if (picture != null) {
            Spacer(Modifier.height(8.dp))
            Image(
                picture, "The screen", Modifier.fillMaxWidth().heightIn(max = 260.dp).clip(RoundedCornerShape(theme.controlRadius)),
                contentScale = ContentScale.Fit,
            )
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            EButton("Deny", { answer("deny") }, kind = ButtonKind.Danger)
            Spacer(Modifier.weight(1f))
            if (a.once) {
                EButton("Allow", { answer("once") }, kind = ButtonKind.Primary)
            } else {
                EButton("Once", { answer("once") })
                EButton("In This Chat", { answer("chat") }, kind = ButtonKind.Primary)
            }
        }
    }
}
