package com.editr.android.ui

import android.provider.Settings as SystemSettings
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.abs

/**
 * Retro's artwork, drawn as on the Mac (macos/EditR/Views/Retro.swift and Design/RETRO.md): whole
 * squares at whole-pixel sizes, the six spectrum steps for graphics only, and no motion when the
 * phone's animations are off.
 */
object PixelSpectrum {
    val colors = listOf(0xFFBE00, 0xFF9B00, 0xFF7900, 0xFF5229, 0xE93621, 0xC91825).map { Color(0xFF000000 or it.toLong()) }
}

/** The six spectrum steps side by side: a small landmark beside Retro's section titles. */
@Composable
fun PixelSpectrumBar(modifier: Modifier = Modifier) {
    Canvas(modifier.clearAndSetSemantics { }) {
        val step = size.width / PixelSpectrum.colors.size
        PixelSpectrum.colors.forEachIndexed { i, color ->
            drawRect(color, Offset(i * step, 0f), Size(step + 0.5f, size.height))
        }
    }
}

private fun rgb(value: Int) = Color(0xFF000000 or value.toLong())

/** Whether the phone's animations are off (Developer options or Remove animations). */
@Composable
fun reducedMotion(): Boolean {
    val context = LocalContext.current
    return remember {
        SystemSettings.Global.getFloat(context.contentResolver, SystemSettings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }
}

/** A kingfisher perched on an open notebook, 21 by 18 cells. Decorative: hidden from TalkBack. */
@Composable
fun PixelReader(unit: Dp = 3.dp) {
    val theme = LocalTheme.current
    // A cell is a whole number of pixels, so squares stay crisp.
    val cell = with(LocalDensity.current) { unit.roundToPx().coerceAtLeast(1) }
    val ink = if (theme.dark) rgb(0x8FA6DA) else rgb(0x22223A)
    val palette = mapOf(
        'b' to rgb(0x315DB8), 'c' to rgb(0x62C9CF), 'k' to ink, 'w' to rgb(0xFFFAE5),
        'y' to PixelSpectrum.colors[0], 'o' to PixelSpectrum.colors[2], 'r' to PixelSpectrum.colors[4],
    )
    val (width, height) = with(LocalDensity.current) { (cell * 21).toDp() to (cell * 18).toDp() }
    Canvas(Modifier.size(width, height).clearAndSetSemantics { }) {
        readerRows.forEachIndexed { y, row ->
            row.forEachIndexed { x, key ->
                val color = palette[key] ?: return@forEachIndexed
                drawRect(color, Offset((x * cell).toFloat(), (y * cell).toFloat()), Size(cell.toFloat(), cell.toFloat()))
            }
        }
    }
}

private val readerRows = listOf(
    "        bbbbbb       ",
    "      bbbbbbbbc      ",
    "     bbbcccccccc     ",
    "    bbbccwwcckkk     ",
    "   bbbccwwkkwkkkkkkk ",
    "   bbcccywwwwkkkk    ",
    "   bbbbyyyyyy        ",
    "  bbbccoyyyyo        ",
    "  bbcccooyyyo        ",
    " bbcbbbooooy         ",
    " bbccboorro          ",
    "bbbbb rrro           ",
    "bb    k  k           ",
    "   kkkkk   kkkkk     ",
    "  kwwwwwkkkwwwwwk    ",
    "  rkkkwwwkwwwkkkr    ",
    "  rrrrkkkkkkkrrrr    ",
    "      rrrrrrr        ",
)

/**
 * Retro's activity mark: a square chase while waiting, a travelling crest while writing. It
 * advances eight ticks a second while drawn and holds still when animations are off.
 */
@Composable
fun PixelActivity(writing: Boolean = false) {
    val theme = LocalTheme.current
    val still = reducedMotion()
    var beat by remember { mutableIntStateOf(2) }
    LaunchedEffect(still) {
        if (still) return@LaunchedEffect
        var last = 0L
        while (true) {
            withFrameNanos { now ->
                if (now - last >= 125_000_000L) {
                    beat = (beat + 1) % 8
                    last = now
                }
            }
        }
    }
    val path = listOf(0, 1, 2, 5, 8, 7, 6, 3)
    val density = LocalDensity.current
    Canvas(Modifier.size(if (writing) 39.dp else 16.dp, 16.dp).clearAndSetSemantics { }) {
        val u = with(density) { 1.dp.toPx() }
        path.forEachIndexed { index, cell ->
            val age = (beat + 8 - index) % 8
            val color = if (age < 6) PixelSpectrum.colors[age] else theme.hairline
            val x = if (writing) index * 5 else (cell % 3) * 6
            val y = if (writing) (if (age < 3) abs(age - 1) * 4 else 8) else (cell / 3) * 6
            drawRect(color, Offset(x * u, y * u), Size(4 * u, 4 * u))
        }
    }
}

/**
 * Work in progress with no measured amount: Retro's square chase, Folio's nib and Bloom's shape
 * as on the Mac, else the system spinner.
 */
@Composable
fun Busy(size: Dp = 32.dp, stroke: Dp = 3.dp) {
    val theme = LocalTheme.current
    when (theme.style) {
        Style.Retro -> PixelActivity()
        Style.Folio, Style.Bloom -> ThinkingMark(writing = false, compact = size < 24.dp)
        Style.Native -> CircularProgressIndicator(Modifier.size(size), color = theme.primary, strokeWidth = stroke)
    }
}
