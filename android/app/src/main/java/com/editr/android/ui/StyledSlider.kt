package com.editr.android.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * What a slider is for. Each style has one drawing language, and the purpose changes how it
 * reads within it, as on the Mac (macos/EditR/Views/StyledSlider.swift):
 * Level steps up in strength (effort); Amount is how much of something (length, time, usage);
 * Rate is a tempo around a usual setting (speed, pace), filled from that setting like a DJ's
 * pitch fader.
 */
enum class SliderPurpose { Level, Amount, Rate }

/**
 * A slider drawn in the app's style. Native keeps Material's slider in the system colours.
 * Folio draws a ruler: a fine rule, ticks and a slim marker, rust only for strength and tempo.
 * Bloom draws Material's thick tonal track and pill handle, filling a rate from its centre.
 * Retro draws DJ hardware on the pixel grid: a recessed tray of cells lit in the spectrum for
 * effort (a small landmark, as Design/RETRO.md allows) or in ink for amounts, under a dark fader
 * cap, and a pitch scale for rates; the cap steps from cell to cell and never glides. [marks]
 * names the stops under the track, such as MIN · LOW · MED · HIGH · MAX. TalkBack, snapping and
 * the end-of-drag callback are the same in every style.
 *
 * [steps] counts the stops between the ends, as Material's slider does.
 */
@Composable
fun StyledSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    label: String,
    valueLabel: String,
    modifier: Modifier = Modifier,
    range: ClosedFloatingPointRange<Float> = 0f..1f,
    steps: Int = 0,
    purpose: SliderPurpose = SliderPurpose.Level,
    origin: Float? = null,
    enabled: Boolean = true,
    low: String? = null,
    high: String? = null,
    active: Boolean = false,
    marks: List<String> = emptyList(),
    onValueChangeFinished: () -> Unit = {},
) {
    val theme = LocalTheme.current
    Column(modifier) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        if (low != null) {
            T(low, TextKind.Caption, color = theme.secondaryText, maxLines = 1)
            Spacer(Modifier.width(8.dp))
        }
        val track = Modifier.weight(1f)
        if (theme.isNative) {
            Slider(
                value = value, onValueChange = onValueChange, valueRange = range, steps = steps, enabled = enabled,
                onValueChangeFinished = onValueChangeFinished,
                modifier = track.semantics { contentDescription = label; stateDescription = valueLabel },
                colors = SliderDefaults.colors(
                    thumbColor = theme.primary, activeTrackColor = theme.primary, inactiveTrackColor = theme.secondaryContainer,
                    activeTickColor = theme.onPrimary.copy(alpha = 0.6f), inactiveTickColor = theme.secondaryText.copy(alpha = 0.5f),
                ),
            )
        } else {
            Drawn(value, onValueChange, onValueChangeFinished, label, valueLabel, range, steps, purpose, origin, enabled, active, track)
        }
        if (high != null) {
            Spacer(Modifier.width(8.dp))
            T(high, TextKind.Caption, color = theme.secondaryText, maxLines = 1)
        }
    }
    if (marks.isNotEmpty()) Scale(marks, if (steps > 0) ((value - range.start) / ((range.endInclusive - range.start) / (steps + 1))).roundToInt() else null)
    }
}

/** The stops' words under the track: Retro's mono eyebrow with dots between, small captions otherwise. */
@Composable
private fun Scale(marks: List<String>, current: Int?) {
    val theme = LocalTheme.current
    val retro = theme.style == Style.Retro
    Row(Modifier.fillMaxWidth().padding(top = 2.dp).clearAndSetSemantics {}, verticalAlignment = Alignment.CenterVertically) {
        marks.forEachIndexed { i, mark ->
            if (i > 0) {
                Spacer(Modifier.weight(1f))
                if (retro) {
                    T("·", TextKind.Caption, color = theme.secondaryText)
                    Spacer(Modifier.weight(1f))
                }
            }
            val colour = if (i == current) theme.text else theme.secondaryText
            if (retro) T(mark.uppercase(), color = colour, maxLines = 1, style = theme.eyebrow)
            else T(mark, TextKind.Caption, color = colour, maxLines = 1)
        }
    }
}

@Composable
private fun Drawn(
    value: Float,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
    label: String,
    valueLabel: String,
    range: ClosedFloatingPointRange<Float>,
    steps: Int,
    purpose: SliderPurpose,
    origin: Float?,
    enabled: Boolean,
    active: Boolean,
    modifier: Modifier,
) {
    val theme = LocalTheme.current
    val reduced = reducedMotion()
    val change by rememberUpdatedState(onValueChange)
    val finish by rememberUpdatedState(onValueChangeFinished)
    val span = range.endInclusive - range.start
    fun fractionOf(v: Float) = if (span > 0f) ((v - range.start) / span).coerceIn(0f, 1f) else 0f
    fun snap(v: Float): Float {
        val clamped = v.coerceIn(range.start, range.endInclusive)
        if (steps <= 0) return clamped
        val gap = span / (steps + 1)
        return range.start + ((clamped - range.start) / gap).roundToInt() * gap
    }
    val retro = theme.style == Style.Retro
    // Retro moves in whole cells; the others glide, unless animations are off.
    val shown by animateFloatAsState(
        fractionOf(value),
        animationSpec = if (retro || reduced) androidx.compose.animation.core.snap<Float>() else androidx.compose.animation.core.tween<Float>(180),
        label = "slider",
    )
    // Retro: a move lights three cells above the value, like a VU meter's peak, falling back one a
    // tick; while work runs the lit cells dance at eight ticks a second. Bloom's handle narrows
    // while held. Nothing moves when the phone's animations are off.
    var peak by remember { mutableIntStateOf(0) }
    var tick by remember { mutableIntStateOf(0) }
    var pressing by remember { mutableStateOf(false) }
    LaunchedEffect(value) {
        if (!retro || reduced) return@LaunchedEffect
        peak = 3
        while (peak > 0) {
            delay(125)
            peak -= 1
        }
    }
    val pulsing = active && retro && !reduced
    LaunchedEffect(pulsing) {
        while (pulsing) {
            delay(125)
            tick += 1
        }
    }
    val handle by animateFloatAsState(if (pressing && !reduced) 3f else 5f, label = "handle")
    val start = if (purpose == SliderPurpose.Rate) fractionOf(origin ?: (range.start + span / 2)) else 0f
    // Retro's cap stops at the ends of its tray, so its centre runs half a cap in from each end.
    val insetDp = if (retro && purpose != SliderPurpose.Rate) 7f else 0f
    val stops = if (steps in 0..10 && steps + 2 <= 12 && (steps > 0 || purpose == SliderPurpose.Level)) steps + 2 else null
    Canvas(
        modifier
            .height(if (retro && purpose != SliderPurpose.Rate) 32.dp else 44.dp)
            .alpha(if (enabled) 1f else 0.45f)
            .pointerInput(enabled, range, steps) {
                if (!enabled) return@pointerInput
                val inset = insetDp * density
                detectTapGestures { change(snap(range.start + (it.x - inset) / (size.width - inset * 2) * span)); finish() }
            }
            .pointerInput(enabled, range, steps) {
                if (!enabled) return@pointerInput
                val inset = insetDp * density
                val at = { x: Float -> snap(range.start + (x - inset) / (size.width - inset * 2) * span) }
                detectHorizontalDragGestures(
                    onDragStart = {
                        pressing = true
                        change(at(it.x))
                    },
                    onDragEnd = {
                        pressing = false
                        finish()
                    },
                    onDragCancel = {
                        pressing = false
                        finish()
                    },
                ) { pointer, _ -> change(at(pointer.position.x)) }
            }
            .semantics {
                contentDescription = label
                stateDescription = valueLabel
                progressBarRangeInfo = ProgressBarRangeInfo(value, range, steps)
                if (enabled) {
                    setProgress { target -> change(snap(target)); finish(); true }
                } else {
                    disabled()
                }
            },
    ) {
        when (theme.style) {
            Style.Folio -> folio(theme, shown, start, purpose, stops)
            Style.Bloom -> bloom(theme, shown, start, purpose, stops, handle)
            else -> if (purpose == SliderPurpose.Rate) retroFader(theme, shown, start, purpose, stops, peak, if (pulsing) tick else null)
                else retroMeter(theme, shown, purpose, steps > 0, peak, if (pulsing) tick else null)
        }
    }
}

private fun ticks(stops: Int?): List<Float> =
    stops?.let { n -> (0 until n).map { it / (n - 1f) } } ?: (0..10).map { it / 10f }

/** A ruler: fine rule, ticks, a line from the start to a slim upright marker. */
private fun DrawScope.folio(theme: Theme, f: Float, start: Float, purpose: SliderPurpose, stops: Int?) {
    val mid = size.height / 2
    val w = size.width
    val ink = if (purpose == SliderPurpose.Amount) theme.text else theme.primary
    val lo = minOf(f, start)
    val hi = maxOf(f, start)
    drawRect(theme.hairline, Offset(0f, mid - 0.5.dp.toPx()), Size(w, 1.dp.toPx()))
    drawRect(ink, Offset(w * lo, mid - 0.75.dp.toPx()), Size(w * (hi - lo), 1.5.dp.toPx()))
    ticks(stops).forEach { t ->
        val usual = purpose == SliderPurpose.Rate && abs(t - start) < 0.001f
        val inside = stops != null && t >= lo - 0.001f && t <= hi + 0.001f
        val h = (if (usual) 12 else if (stops == null) 4 else 6).dp.toPx()
        drawRect(
            if (inside) ink else theme.secondaryText.copy(alpha = if (usual) 1f else 0.6f),
            Offset(w * t - 0.5.dp.toPx(), mid - h / 2), Size(1.dp.toPx(), h),
        )
    }
    val mw = 3.dp.toPx()
    val mh = 16.dp.toPx()
    drawRoundRect(ink, Offset((w * f - mw / 2).coerceIn(0f, w - mw), mid - mh / 2), Size(mw, mh), CornerRadius(1.dp.toPx()))
}

/** Material's tonal track and pill handle with a gap of canvas around it. */
private fun DrawScope.bloom(theme: Theme, f: Float, start: Float, purpose: SliderPurpose, stops: Int?, handle: Float) {
    val mid = size.height / 2
    val w = size.width
    val th = 14.dp.toPx()
    val r = CornerRadius(th / 2)
    drawRoundRect(theme.primaryContainer, Offset(0f, mid - th / 2), Size(w, th), r)
    val x = w * f
    if (purpose == SliderPurpose.Rate) {
        val from = w * start
        drawRect(theme.primary, Offset(minOf(x, from), mid - th / 2), Size(abs(x - from), th))
        drawRoundRect(theme.onPrimaryContainer, Offset(from - 1.dp.toPx(), mid - 4.dp.toPx()), Size(2.dp.toPx(), 8.dp.toPx()), CornerRadius(1.dp.toPx()))
    } else {
        drawRoundRect(theme.primary, Offset(0f, mid - th / 2), Size(maxOf(x, th), th), r)
    }
    if (purpose == SliderPurpose.Level && stops != null) {
        val dot = 2.dp.toPx()
        (0 until stops).forEach { i ->
            val t = i / (stops - 1f)
            drawCircle(if (t <= f) theme.onPrimary else theme.primary, dot, Offset(th / 2 + (w - th) * t, mid))
        }
    }
    val hw = handle.dp.toPx()
    val gap = (3f + (5f - handle) / 2).dp.toPx()
    val hx = (x - hw / 2).coerceIn(gap, w - hw - gap)
    val hh = 28.dp.toPx()
    drawRoundRect(theme.canvas, Offset(hx - gap, mid - hh / 2), Size(hw + gap * 2, hh), CornerRadius(hw))
    drawRoundRect(theme.primary, Offset(hx, mid - hh / 2), Size(hw, hh), CornerRadius(hw / 2))
}

/**
 * A recessed tray of square cells under a dark fader cap, as on the Mac. Effort lights the cells
 * in the spectrum, amounts in ink. While work runs, a dim cell travels through the lit ones.
 */
private fun DrawScope.retroMeter(theme: Theme, f: Float, purpose: SliderPurpose, stepped: Boolean, peak: Int, tick: Int?) {
    val px = { d: Int -> d.dp.toPx().roundToInt().toFloat() }
    val w = size.width
    val mid = (size.height / 2).roundToInt().toFloat()
    val pad = px(3)
    val cell = px(7)
    val gap = px(2)
    val pitch = cell + gap
    val inner = maxOf(w - pad * 2, pitch)
    val count = maxOf(((inner + gap) / pitch).toInt(), 2)
    val lead = ((inner - (count * pitch - gap)) / 2).toInt() + pad
    val centre = { i: Int -> lead + i * pitch + cell / 2 }
    val inset = px(7)
    var x = inset + (w - inset * 2) * f
    if (!stepped) x = centre(((x - lead - cell / 2) / pitch).roundToInt().coerceIn(0, count - 1))
    val lit = (0 until count).count { centre(it) <= x + 0.5f }
    val crest = if (tick != null && lit > 1) tick % lit else -1
    val tray = px(18)
    val corner = CornerRadius(px(3))
    drawRoundRect(theme.hairline.copy(alpha = 0.35f), Offset(0f, mid - tray / 2), Size(w, tray), corner)
    drawRoundRect(theme.hairline, Offset(0.5f, mid - tray / 2 + 0.5f), Size(w - 1f, tray - 1f), corner, style = Stroke(1.dp.toPx()))
    val ch = px(12)
    for (i in 0 until count) {
        val on = i < lit
        val peaked = !on && i < lit + peak
        val ink = if (purpose == SliderPurpose.Level) PixelSpectrum.colors[minOf(5, i * 6 / count)] else theme.text
        val colour = when {
            on -> ink.copy(alpha = if (i == crest) 0.5f else 1f)
            peaked -> ink.copy(alpha = 0.45f)
            else -> theme.hairline
        }
        drawRect(colour, Offset(lead + i * pitch, mid - ch / 2), Size(cell, ch))
    }
    // The fader cap: a dark block with a lit groove, standing proud of the tray.
    val cw = px(14)
    val capH = px(26)
    val cx = (x - cw / 2).roundToInt().toFloat().coerceIn(0f, w - cw)
    drawRoundRect(theme.text, Offset(cx, mid - capH / 2), Size(cw, capH), CornerRadius(px(2)))
    drawRect(
        if (purpose == SliderPurpose.Level) PixelSpectrum.colors[3] else theme.canvas,
        Offset(cx + cw / 2 - px(1), mid - capH / 2 + px(4)), Size(px(2), px(9)),
    )
}

/** A pitch scale on the pixel grid: thin lines and a square cap that lands on a line. */
private fun DrawScope.retroFader(theme: Theme, f: Float, start: Float, purpose: SliderPurpose, stops: Int?, peak: Int, tick: Int?) {
    val rate = purpose == SliderPurpose.Rate
    val px = { d: Int -> d.dp.toPx().roundToInt().toFloat() }
    val cell = px(if (rate) 2 else 6)
    val gap = px(if (rate) 4 else 2)
    val pitch = cell + gap
    val w = size.width
    val mid = (size.height / 2).roundToInt().toFloat()
    val count = maxOf(((w + gap) / pitch).toInt(), 2)
    val lo = minOf(f, start)
    val hi = maxOf(f, start)
    val usual = (start * (count - 1)).roundToInt()
    val above = (hi * count).roundToInt()
    val phase = tick ?: 0
    for (i in 0 until count) {
        val centre = (i + 0.5f) / count
        val lit = if (rate) i == usual || (centre >= lo && centre <= hi) else centre > lo && centre < hi
        val peaked = !lit && !rate && i >= above && i < above + peak
        val ink = when (purpose) {
            SliderPurpose.Level -> PixelSpectrum.colors[minOf(5, i * 6 / count)]
            SliderPurpose.Amount -> theme.text
            SliderPurpose.Rate -> theme.primary
        }
        val colour: Color = if (lit) ink else if (peaked) ink.copy(alpha = 0.45f) else theme.hairline
        val p = if (lit) phase else 0
        val h = when (purpose) {
            SliderPurpose.Level -> px(if ((i + p) % 2 == 0) 10 else 6)
            SliderPurpose.Amount -> px(if (tick != null && lit && i % 6 == tick % 6) 10 else 8)
            SliderPurpose.Rate -> px(if (i == usual) 16 else if (abs(i - usual - p) % 4 == 0) 10 else 5)
        }
        drawRect(colour, Offset(i * pitch, mid - (h / 2).roundToInt()), Size(cell, h))
    }
    if (!rate && stops != null) {
        val dot = px(2)
        (0 until stops).forEach { i ->
            drawRect(theme.text, Offset(((w - dot) * i / (stops - 1)).roundToInt().toFloat(), mid + px(10)), Size(dot, dot))
        }
    }
    // The cap: a square block with a one-point rule and a groove, snapped to the cell grid.
    val cw = px(12)
    val ch = px(20)
    val cx = (((w * f - cw / 2) / pitch).roundToInt() * pitch).coerceIn(0f, w - cw)
    val top = mid - ch / 2
    drawRect(theme.surface, Offset(cx, top), Size(cw, ch))
    val line = px(1)
    drawRect(theme.text, Offset(cx + line / 2, top + line / 2), Size(cw - line, ch - line), style = Stroke(line))
    drawRect(if (rate) theme.primary else theme.text, Offset(cx + cw / 2 - px(1), mid - px(5)), Size(px(2), px(10)))
}
