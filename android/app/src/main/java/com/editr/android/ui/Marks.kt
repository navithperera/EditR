package com.editr.android.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/**
 * Seconds since the mark was first drawn, advancing every frame while `moving`, else `still`
 * (the one still pose). Only marks on screen are composed, so nothing ticks off screen.
 */
@Composable
private fun clock(moving: Boolean, still: Double): Double {
    var t by remember { mutableDoubleStateOf(still) }
    LaunchedEffect(moving) {
        if (!moving) {
            t = still
            return@LaunchedEffect
        }
        val start = withFrameNanos { it }
        while (true) withFrameNanos { now -> t = 10 + (now - start) / 1e9 }
    }
    return t
}

/**
 * What shows while an AI thinks or a task runs with no measure of progress, drawn in the style,
 * as the Mac's ThinkingMark (macos/EditR/Views/VoiceMarks.swift). Retro keeps its pixel crest;
 * Folio rules a fine rust line with a slim nib, then lets the ink fade and rules it again; Bloom
 * turns and morphs a seven-lobed shape in a tonal circle; Native shows three dots in a tinted
 * capsule. Each holds one still pose when the phone's animations are off.
 */
@Composable
fun ThinkingMark(writing: Boolean = true, compact: Boolean = false) {
    val theme = LocalTheme.current
    val still = reducedMotion()
    when (theme.style) {
        Style.Retro -> PixelActivity(writing = writing && !compact)
        Style.Folio -> {
            val t = clock(!still, 0.55)
            val ink = theme.primary
            val hairline = theme.hairline
            Canvas(Modifier.size(if (compact) 28.dp else 40.dp, 16.dp).clearAndSetSemantics { }) {
                val u = 1.dp.toPx()
                val period = 1.8
                val p = if (t < 10) t else (t % period) / period
                val written = min(p / 0.6, 1.0).toFloat()
                val fade = (if (p < 0.75) 1.0 else max(0.0, 1 - (p - 0.75) / 0.25)).toFloat()
                val y = size.height - 4 * u
                drawRect(hairline, Offset(0f, y), Size(size.width, u))
                val head = (size.width - 3 * u) * written
                drawRect(ink.copy(alpha = fade), Offset(0f, y - 0.25f * u), Size(head, 1.5f * u))
                // The nib stands at the head while it writes, and lifts away as the ink fades.
                drawRoundRect(
                    ink.copy(alpha = if (p < 0.6) 1f else fade), Offset(head, y - 9 * u), Size(3 * u, 11 * u),
                    CornerRadius(u, u),
                )
            }
        }
        Style.Bloom -> {
            val t = clock(!still, 0.3)
            val ink = theme.primary
            val side = if (compact) 18.dp else 28.dp
            Canvas(Modifier.size(side).clearAndSetSemantics { }) {
                val c = Offset(size.width / 2, size.height / 2)
                drawCircle(ink.copy(alpha = 0.16f))
                val lobes = 7.0
                val swell = 0.09 + 0.07 * sin(t * 2 * PI / 1.4)
                val turn = t * 2 * PI / 2.4
                val radius = size.width * 0.3 * (1 + 0.06 * sin(t * 2 * PI / 1.4 + PI / 2))
                val shape = Path()
                for (step in 0..96) {
                    val angle = step / 96.0 * 2 * PI
                    val r = radius * (1 + swell * cos(lobes * angle))
                    val x = (c.x + r * cos(angle + turn)).toFloat()
                    val y = (c.y + r * sin(angle + turn)).toFloat()
                    if (step == 0) shape.moveTo(x, y) else shape.lineTo(x, y)
                }
                shape.close()
                drawPath(shape, ink)
            }
        }
        Style.Native -> {
            val t = clock(!still, 0.0)
            val ink = theme.primary
            Row(
                Modifier.clip(CircleShape).background(ink.copy(alpha = 0.14f))
                    .padding(horizontal = if (compact) 8.dp else 12.dp, vertical = 6.dp)
                    .clearAndSetSemantics { },
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // The lit dot steps from left to right, as the Mac's ellipsis does.
                repeat(3) { i ->
                    val lit = if (still) 1f else {
                        val phase = ((t * 2.5 - i * 0.33) % 1.0 + 1.0) % 1.0
                        (0.35 + 0.65 * max(0.0, cos(phase * 2 * PI))).toFloat()
                    }
                    Box(Modifier.size(if (compact) 5.dp else 6.dp).clip(CircleShape).background(ink.copy(alpha = lit)))
                }
            }
        }
    }
}

/** The red of a live session's dot: Retro's last spectrum step, as on the Mac. */
private val liveRed: Color get() = PixelSpectrum.colors[5]

/**
 * The Live button's face in the style, with a red dot that pulses while on air, as the Mac's
 * LiveMark. Native keeps the waveform. Retro is a camera's tally light: a pixel record dot and
 * LIVE in mono that throws a ring of pixels. Folio is a fine-ruled pill that fills with rust, its
 * dot swelling and spreading a ring like ink. Bloom is a tonal circle that springs open into a
 * pill with a pulsing dot, bars that follow the microphone and a glow that swells with your voice.
 * Only a live session moves; with animations off it holds a steady red dot.
 */
@Composable
fun LiveMark(on: Boolean, level: Float, height: Dp = 46.dp) {
    val theme = LocalTheme.current
    val still = reducedMotion()
    val moving = on && !still
    when (theme.style) {
        Style.Retro -> {
            val t = clock(moving, 0.0)
            val tick = if (moving) (t * 8).toInt() % 8 else 0
            val red = liveRed
            val off = theme.secondaryText
            Row(
                Modifier.height(height).border(1.dp, if (on) red else theme.hairline, RoundedCornerShape(3.dp))
                    .padding(start = 7.dp, end = 11.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Canvas(Modifier.size(22.dp).clearAndSetSemantics { }) {
                    val u = 1.dp.toPx()
                    val mid = size.width / 2
                    if (moving && tick < 4) {
                        val reach = (6 + tick * 2) * u
                        val fade = 0.55f - tick * 0.13f
                        listOf(-1f to 0f, 1f to 0f, 0f to -1f, 0f to 1f, -0.7f to -0.7f, 0.7f to -0.7f, -0.7f to 0.7f, 0.7f to 0.7f)
                            .forEach { (dx, dy) ->
                                drawRect(red.copy(alpha = fade), Offset(mid + dx * reach - u, mid + dy * reach - u), Size(2 * u, 2 * u))
                            }
                    }
                    val lit = !moving || tick < 5
                    listOf("0110", "1111", "1111", "0110").forEachIndexed { row, cells ->
                        cells.forEachIndexed { column, cell ->
                            if (cell == '1') drawRect(
                                if (on) (if (lit) red else red.copy(alpha = 0.35f)) else off,
                                Offset(mid - 5 * u + column * 2.5f * u, mid - 5 * u + row * 2.5f * u), Size(2.5f * u, 2.5f * u),
                            )
                        }
                    }
                }
                Spacer(Modifier.width(4.dp))
                Text("LIVE", style = theme.font(TextKind.Caption, FontWeight.SemiBold), color = if (on) theme.text else theme.secondaryText)
            }
        }
        Style.Folio -> {
            val t = clock(moving, 10.0)
            val beat = if (moving) (t % 1.6) / 1.6 else 1.0
            val swell = if (moving && beat < 0.4) (1 + 0.35 * sin(beat / 0.4 * PI)).toFloat() else 1f
            val pill = RoundedCornerShape(height / 2)
            val red = liveRed
            val ring = theme.onPrimary
            val outline = theme.primary
            Row(
                Modifier.height(height)
                    .then(if (on) Modifier.clip(pill).background(theme.primary) else Modifier.border(1.dp, theme.hairline, pill))
                    .padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Canvas(Modifier.size(18.dp).clearAndSetSemantics { }) {
                    val u = 1.dp.toPx()
                    if (moving) drawCircle(
                        red.copy(alpha = (0.7 * (1 - beat)).toFloat()), radius = (3.5f + 6 * beat.toFloat()) * u, style = Stroke(u),
                    )
                    val r = 3.5f * u * swell
                    if (on) drawCircle(red, r)
                    drawCircle(if (on) ring.copy(alpha = 0.9f) else outline, r, style = Stroke(if (on) u else 1.2f * u))
                }
                Spacer(Modifier.width(5.dp))
                Text(
                    "LIVE", style = theme.font(TextKind.Caption, FontWeight.SemiBold).copy(letterSpacing = 1.2.sp),
                    color = if (on) theme.onPrimary else theme.secondaryText,
                )
            }
        }
        Style.Bloom -> {
            val t = clock(moving, 10.0)
            val heard = if (still) 0.4f else level.coerceIn(0f, 1f)
            val glow by animateDpAsState(if (on && !still) (2 + 5 * heard).dp else 0.dp, label = "glow")
            val width by animateDpAsState(
                if (on) 104.dp else height,
                if (still) spring(stiffness = Spring.StiffnessHigh) else spring(dampingRatio = 0.62f, stiffness = Spring.StiffnessMediumLow),
                label = "open",
            )
            val halo = theme.primary.copy(alpha = 0.22f)
            Row(
                Modifier
                    // A soft glow that swells with your voice, drawn outside the pill so the row keeps its height.
                    .drawBehind {
                        if (glow > 0.dp) {
                            val g = glow.toPx()
                            drawRoundRect(halo, Offset(-g, -g), Size(size.width + 2 * g, size.height + 2 * g), CornerRadius(size.height / 2 + g))
                        }
                    }
                    .height(height).width(width).clip(CircleShape).background(if (on) theme.primary else theme.secondaryContainer),
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (on) {
                    val beat = if (moving) (t % 1.2) / 1.2 else 1.0
                    val red = liveRed
                    Canvas(Modifier.size(16.dp).clearAndSetSemantics { }) {
                        val u = 1.dp.toPx()
                        drawCircle(red.copy(alpha = (0.4 * (1 - beat)).toFloat()), (3.5f + 4.5f * beat.toFloat()) * u)
                        drawCircle(red, 3.5f * u)
                    }
                    Spacer(Modifier.width(5.dp))
                    // Three bars that follow the microphone, so a live session shows it hears.
                    Row(Modifier.height(16.dp), horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically) {
                        listOf(0.6f, 1f, 0.75f).forEach { share ->
                            Box(Modifier.width(3.dp).height((5 + 11 * heard * share).dp).clip(CircleShape).background(theme.onPrimary))
                        }
                    }
                    Spacer(Modifier.width(6.dp))
                    Text("Live", style = theme.font(TextKind.Caption, FontWeight.SemiBold), color = theme.onPrimary, maxLines = 1)
                } else {
                    Icon(Icons.Rounded.GraphicEq, null, tint = theme.text, modifier = Modifier.size(22.dp))
                }
            }
        }
        Style.Native -> Box(
            Modifier.size(height).clip(CircleShape).background(if (on) theme.primary else theme.secondaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.Rounded.GraphicEq, null, tint = if (on) theme.onPrimary else theme.text, modifier = Modifier.size(24.dp))
        }
    }
}
