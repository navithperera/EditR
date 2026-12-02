package com.editr.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The same drawn profile pictures as WavR on the Mac: a pixel critter for Claude, a knot for
 *  ChatGPT, a prompt for Codex, a sparkle for Gemini, an arch for Antigravity. */
enum class Look { Owner, Claude, ChatGPT, Codex, Gemini, Apple, Antigravity, Local, Other }

fun look(name: String): Look {
    val key = name.lowercase()
    if (name == "You") return Look.Owner
    return listOf(
        "claude" to Look.Claude, "chatgpt" to Look.ChatGPT, "gpt" to Look.ChatGPT, "openai" to Look.ChatGPT,
        "codex" to Look.Codex, "gemini" to Look.Gemini, "apple" to Look.Apple, "antigravity" to Look.Antigravity,
        "agy" to Look.Antigravity, "lm studio" to Look.Local,
    ).firstOrNull { key.startsWith(it.first) }?.second ?: Look.Other
}

private val critter = listOf(
    "..########..",
    "..##o##o##..",
    "############",
    "..########..",
    "..########..",
    "..#.#..#.#..",
    "..#.#..#.#..",
)

private fun otherColor(name: String): Color {
    val palette = listOf(0xE0634D, 0x3E8E7E, 0x7A5CC2, 0xC0862B, 0x3D7CC9, 0xB5527A, 0x5A8F3C)
    val i = name.fold(0) { a, c -> (a * 31 + c.code) and 0x7fffffff } % palette.size
    return Color(0xFF000000 or palette[i].toLong())
}

@Composable
fun Avatar(name: String, size: Dp = 32.dp) {
    val theme = LocalTheme.current
    val l = look(name)
    val bg = when (l) {
        Look.Claude -> Color(0xFFF5EDE0)
        Look.ChatGPT -> Color(0xFF141414)
        Look.Codex -> Color(0xFF333D85)
        Look.Gemini, Look.Apple, Look.Antigravity -> Color.White
        Look.Local -> Color(0xFF5856D6)
        Look.Owner -> theme.primary
        Look.Other -> otherColor(name)
    }
    Box(
        Modifier.size(size).clip(CircleShape).background(bg).border(1.dp, theme.text.copy(alpha = 0.08f), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        val s = size.value
        when (l) {
            Look.Claude -> Canvas(Modifier.padding((s * 0.16f).dp).size((s * 0.68f).dp)) {
                val cols = critter[0].length
                val cell = minOf(this.size.width / cols, this.size.height / critter.size)
                val ox = (this.size.width - cell * cols) / 2
                val oy = (this.size.height - cell * critter.size) / 2
                critter.forEachIndexed { y, row ->
                    row.forEachIndexed { x, p ->
                        if (p != '.') drawRect(
                            if (p == 'o') Color(0xFF1F1F1F) else Color(0xFFD97857),
                            Offset(ox + x * cell, oy + y * cell), Size(cell + 0.5f, cell + 0.5f),
                        )
                    }
                }
            }
            Look.ChatGPT -> Canvas(Modifier.size((s * 0.6f).dp)) {
                val r = minOf(this.size.width, this.size.height) / 2
                repeat(6) { step ->
                    rotate(60f * step) {
                        drawRoundRect(
                            Color.White, Offset(center.x - r * 0.28f, center.y - r), Size(r * 0.56f, r * 1.02f),
                            CornerRadius(r * 0.28f), style = Stroke(width = maxOf(1f, s * 0.055f * density)),
                        )
                    }
                }
            }
            Look.Codex -> Text(">_", style = TextStyle(color = Color.White, fontFamily = Fonts.mono, fontWeight = FontWeight.Bold, fontSize = (s * 0.4f).sp))
            Look.Gemini -> Canvas(Modifier.size((s * 0.66f).dp)) {
                val w = this.size.width; val h = this.size.height
                val path = Path().apply {
                    moveTo(w / 2, 0f)
                    quadraticTo(w / 2, h / 2, w, h / 2)
                    quadraticTo(w / 2, h / 2, w / 2, h)
                    quadraticTo(w / 2, h / 2, 0f, h / 2)
                    quadraticTo(w / 2, h / 2, w / 2, 0f)
                }
                drawPath(path, Color(0xFF4585F2))
            }
            Look.Apple -> Icon(Icons.Rounded.AutoAwesome, null, tint = Color(0xFFF28040), modifier = Modifier.size((s * 0.6f).dp))
            Look.Antigravity -> Canvas(Modifier.size((s * 0.52f).dp)) {
                val w = this.size.width; val h = this.size.height
                val path = Path().apply {
                    moveTo(0f, h)
                    cubicTo(w * 0.2f, -h * 0.3f, w * 0.8f, -h * 0.3f, w, h)
                }
                drawPath(path, Color(0xFF4285F5), style = Stroke(width = s * 0.14f * density, cap = StrokeCap.Round))
            }
            Look.Local -> Icon(Icons.Rounded.Memory, null, tint = Color.White, modifier = Modifier.size((s * 0.5f).dp))
            Look.Owner -> Icon(Icons.Rounded.Person, null, tint = theme.onPrimary, modifier = Modifier.size((s * 0.55f).dp))
            Look.Other -> Text(
                name.take(1).uppercase(),
                style = TextStyle(color = Color.White, fontWeight = FontWeight.Bold, fontSize = (s * 0.46f).sp),
            )
        }
    }
}
