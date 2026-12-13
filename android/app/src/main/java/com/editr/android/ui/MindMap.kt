package com.editr.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.sp
import com.editr.android.data.MapNode
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/** One place on the radial map: You, a category, a branch, a memory or a profile section. */
private class Spot(
    val label: String,
    val depth: Int,
    val angle: Double,
    val path: String?,
    val kind: String?,
    val parent: Spot?,
    val category: Int,
) {
    val leaf get() = path != null
}

private fun place(map: List<MapNode>): List<Spot> {
    fun leaves(node: MapNode): Int = max(1, node.notes.size + node.groups.size + node.children.sumOf { leaves(it) })
    val total = map.sumOf { leaves(it) }.coerceAtLeast(1)
    val root = Spot("You", 0, 0.0, null, null, null, -1)
    val spots = mutableListOf(root)
    var start = -PI / 2
    fun walk(node: MapNode, depth: Int, from: Double, span: Double, parent: Spot, category: Int) {
        val here = Spot(node.name, depth, from + span / 2, null, null, parent, category)
        spots += here
        val items = node.groups.map { Triple(it.section, it.path, "profile") } + node.notes.map { Triple(it.title, it.path, it.kind) }
        val unit = span / leaves(node)
        var cursor = from
        for ((title, path, kind) in items) {
            spots += Spot(title, depth + 1, cursor + unit / 2, path, kind, here, category)
            cursor += unit
        }
        for (child in node.children) {
            val s = unit * leaves(child)
            walk(child, depth + 1, cursor, s, here, category)
            cursor += s
        }
    }
    map.forEachIndexed { i, node ->
        val span = 2 * PI * leaves(node) / total
        walk(node, 1, start, span, root, i)
        start += span
    }
    return spots
}

private val palette = listOf(0xE0634D, 0x3E8E7E, 0x7A5CC2, 0xC0862B, 0x3D7CC9, 0xB5527A, 0x5A8F3C, 0x8A6E4B)

/** Your memories as categories and branches, from You outward, as in the Mac's Map view. */
@Composable
fun MindMap(map: List<MapNode>, links: List<Pair<String, String>>, selected: String?, accent: Color, view: AtlasView, modifier: Modifier = Modifier, select: (String?) -> Unit) {
    val theme = LocalTheme.current
    val density = LocalDensity.current.density
    val measurer = rememberTextMeasurer(cacheSize = 256)
    val scope = rememberCoroutineScope()
    val spots = remember(map) { place(map) }
    var size by remember { mutableStateOf(Size.Zero) }
    val maxDepth = spots.maxOfOrNull { it.depth } ?: 1

    /** Rings from the centre: categories close in, memories at the rim, branches between. */
    fun radius(depth: Int): Float {
        if (depth == 0) return 0f
        val rim = min(size.width, size.height) * 0.46f * view.zoom.toFloat()
        val step = if (maxDepth <= 1) 0f else (depth - 1f) / (maxDepth - 1f)
        return rim * (0.42f + 0.58f * step)
    }
    fun at(s: Spot): Offset {
        val r = radius(s.depth)
        return Offset(
            size.width / 2 + (view.panX * density).toFloat() + (r * cos(s.angle)).toFloat(),
            size.height / 2 + (view.panY * density).toFloat() + (r * sin(s.angle)).toFloat(),
        )
    }
    fun color(s: Spot): Color = when {
        s.depth == 0 -> accent
        s.kind != null -> theme.kind(s.kind)
        else -> Color(0xFF000000 or palette[s.category % palette.size].toLong())
    }

    Canvas(
        modifier.fillMaxSize().clipToBounds()
            .semantics { contentDescription = "Memory map, ${map.size} categories" }
            .atlasGestures(view, density, spin = false, scope = scope) { point ->
                val hit = spots.filter { it.leaf }.minByOrNull { val p = at(it); hypot(p.x - point.x, p.y - point.y) }
                    ?.takeIf { val p = at(it); hypot(p.x - point.x, p.y - point.y) < 22 * density }
                select(hit?.path)
            },
    ) {
        size = this.size
        // Stems: gentle curves from each place to its parent.
        for (s in spots) {
            val parent = s.parent ?: continue
            val a = at(parent)
            val b = at(s)
            val path = Path().apply {
                moveTo(a.x, a.y)
                val mid = Offset((a.x + b.x) / 2, (a.y + b.y) / 2)
                val bend = if (parent.depth == 0) mid else Offset(mid.x + (a.x - size.width / 2) * 0.12f, mid.y + (a.y - size.height / 2) * 0.12f)
                quadraticTo(bend.x, bend.y, b.x, b.y)
            }
            val faded = selected != null && s.path != selected && s.leaf
            drawPath(path, color(s).copy(alpha = if (faded) 0.15f else if (s.leaf) 0.35f else 0.55f), style = Stroke((if (s.leaf) 1.2f else 2.2f) * density))
        }
        // Connections between memories, bowed towards the centre so they don't hide the branches.
        val firstSpot = spots.filter { it.leaf }.groupBy { it.path }.mapValues { (_, list) -> list.first() }
        val centre = Offset(size.width / 2 + (view.panX * density).toFloat(), size.height / 2 + (view.panY * density).toFloat())
        val quiet = Path()
        val lit = Path()
        for ((from, to) in links) {
            val a = firstSpot[from] ?: continue
            val b = firstSpot[to] ?: continue
            val pa = at(a)
            val pb = at(b)
            val mid = Offset((pa.x + pb.x) / 2, (pa.y + pb.y) / 2)
            val control = Offset(mid.x + (centre.x - mid.x) * 0.55f, mid.y + (centre.y - mid.y) * 0.55f)
            val target = if (selected != null && (from == selected || to == selected)) lit else quiet
            target.moveTo(pa.x, pa.y)
            target.quadraticTo(control.x, control.y, pb.x, pb.y)
        }
        val dense = (60f / max(links.size, 1)).coerceIn(0.3f, 1f)
        drawPath(quiet, accent.copy(alpha = (if (selected == null) 0.5f else 0.14f) * dense), style = Stroke(1.4f * density))
        drawPath(lit, accent.copy(alpha = 0.2f), style = Stroke(6f * density))
        drawPath(lit, accent, style = Stroke(2.2f * density))
        val occupied = mutableListOf<Rect>()
        // Memories and sections: dots; categories and branches: labelled pills; You: the centre.
        for (s in spots.sortedByDescending { it.depth }) {
            val p = at(s)
            val c = color(s)
            if (s.leaf) {
                val on = s.path == selected
                if (on) drawCircle(accent.copy(alpha = 0.22f), 14 * density, p)
                drawCircle(c, (if (on) 8f else 5.5f) * density, p)
                drawCircle(theme.surface, (if (on) 8f else 5.5f) * density, p, style = Stroke(1.5f * density))
                occupied += Rect(p - Offset(7 * density, 7 * density), Size(14 * density, 14 * density))
            }
        }
        for (s in spots.sortedBy { it.depth }) {
            val p = at(s)
            val c = color(s)
            val on = s.leaf && s.path == selected
            val style = when {
                s.depth == 0 -> TextStyle(fontSize = 14.sp, fontWeight = FontWeight.Bold, color = theme.onPrimary)
                !s.leaf -> TextStyle(fontSize = (if (s.depth == 1) 13 else 12).sp, fontWeight = FontWeight.SemiBold, color = c)
                else -> TextStyle(fontSize = (if (on) 12.5 else 11.0).sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Medium, color = theme.text)
            }
            val text = measurer.measure(if (s.label.length > 24) s.label.take(23) + "…" else s.label, style)
            val w = text.size.width + 16 * density
            val h = text.size.height + 8 * density
            val box = if (s.leaf) {
                val outward = cos(s.angle) >= 0
                Rect(Offset(if (outward) p.x + 9 * density else p.x - 9 * density - w, p.y - h / 2), Size(w, h))
            } else {
                Rect(Offset(p.x - w / 2, p.y - h / 2), Size(w, h))
            }
            if (s.leaf && !on && occupied.any { it.overlaps(box) }) continue
            when {
                s.depth == 0 -> drawRoundRect(accent, box.topLeft, box.size, CornerRadius(h / 2))
                !s.leaf -> {
                    drawRoundRect(theme.surface.copy(alpha = 0.97f), box.topLeft, box.size, CornerRadius(h / 2))
                    drawRoundRect(c.copy(alpha = 0.7f), box.topLeft, box.size, CornerRadius(h / 2), Stroke(1.4f * density))
                }
                else -> drawRoundRect(theme.surface.copy(alpha = if (on) 0.97f else 0.82f), box.topLeft, box.size, CornerRadius(h / 2))
            }
            if (on) drawRoundRect(accent, box.topLeft, box.size, CornerRadius(h / 2), Stroke(1.4f * density))
            drawText(text, topLeft = Offset(box.center.x - text.size.width / 2f, box.center.y - text.size.height / 2f))
            occupied += box
        }
    }
}
