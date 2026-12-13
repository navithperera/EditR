package com.editr.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlin.math.acos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/** Pan (dp), zoom and a flick's spin, shared by the Atlas canvases. */
class AtlasView {
    /** Turn the globe opposite to the finger (Settings › Atlas). */
    var reversed = false
    /** Spin after a flick: 0 for none, 0.1 light to 1 heavy. */
    var momentum = 0.5
    var zoom by mutableDoubleStateOf(1.0)
    var panX by mutableDoubleStateOf(0.0)
    var panY by mutableDoubleStateOf(0.0)
    var coast: Job? = null
}

/**
 * Drag to pan (Orbit: to turn the globe, with momentum), pinch to zoom, tap to pick. Taps report
 * the position; drags and pinches move the view.
 */
fun Modifier.atlasGestures(view: AtlasView, density: Float, spin: Boolean, scope: kotlinx.coroutines.CoroutineScope, tap: (Offset) -> Unit) =
    pointerInput(spin) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            view.coast?.cancel()
            val tracker = VelocityTracker()
            tracker.addPosition(down.uptimeMillis, down.position)
            var travelled = 0f
            var moved = false
            var pinched = false
            while (true) {
                val event = awaitPointerEvent()
                if (event.changes.none { it.pressed }) break
                val zoom = event.calculateZoom()
                val pan = event.calculatePan()
                travelled += pan.getDistance()
                if (zoom != 1f) pinched = true
                if (!moved && (travelled > viewConfiguration.touchSlop || pinched)) moved = true
                if (moved) {
                    val way = if (spin && view.reversed) -1 else 1
                    view.zoom = (view.zoom * zoom).coerceIn(0.35, 12.0)
                    view.panX += way * pan.x / density
                    view.panY += way * pan.y / density
                    event.changes.forEach { it.consume() }
                }
                event.changes.firstOrNull()?.let { tracker.addPosition(it.uptimeMillis, it.position) }
            }
            if (!moved) {
                tap(down.position)
            } else if (spin && !pinched && view.momentum > 0) {
                val v = tracker.calculateVelocity()
                val way = if (view.reversed) -1.0 else 1.0
                val coast = OrbitCoast(way * v.x / density, way * v.y / density, view.momentum)
                if (coast.worth) {
                    view.coast = scope.launch {
                        var last = 0L
                        while (isActive && !coast.stopped) {
                            withFrameNanos { now ->
                                val seconds = if (last == 0L) 0.0 else (now - last) / 1e9
                                last = now
                                val (dx, dy) = coast.advance(seconds)
                                view.panX += dx
                                view.panY += dy
                            }
                        }
                    }
                }
            }
        }
    }

/** The Atlas in Orbit, Canopy or Clusters, drawn like EditR on the Mac. */
@Composable
fun AtlasCanvas(
    graph: AtlasGraph,
    selected: String?,
    accent: Color,
    view: AtlasView,
    modifier: Modifier = Modifier,
    select: (String?) -> Unit,
) {
    val theme = LocalTheme.current
    val density = LocalDensity.current.density
    val measurer = rememberTextMeasurer(cacheSize = 256)
    val scope = rememberCoroutineScope()
    var size by remember { mutableStateOf(Size.Zero) }
    val orbit = graph.layout == AtlasLayout.Orbit
    val selectedIndex = selected?.let { s -> graph.notes.indexOfFirst { it.path == s }.takeIf { it >= 0 } }

    fun camera() = AtlasCamera(size.width, size.height, graph.layout, view.zoom, view.panX, view.panY, density)
    fun radius(i: Int, depth: Double): Float {
        val n = graph.notes.size
        val base = if (n <= 60) 7.0 else if (n <= 250) 5.5 else 4.0
        var r = base + min(4.0, sqrt(graph.degree[i].toDouble()) * 1.2)
        if (orbit) r *= 0.8 + 0.2 * depth
        if (i == selectedIndex) r += 3
        return (r * density).toFloat()
    }

    Canvas(
        modifier.fillMaxSize().clipToBounds()
            .semantics { contentDescription = "Atlas, ${graph.layout.title}, ${graph.notes.size} memories, ${graph.links.size} links" }
            .atlasGestures(view, density, orbit, scope) { point ->
                val cam = camera()
                val hit = graph.points.indices.mapNotNull { i ->
                    val p = cam.project(graph.points[i])
                    if (orbit && p.z < -0.1) return@mapNotNull null
                    val d = hypot(p.x - point.x, p.y - point.y)
                    if (d <= radius(i, p.z) + 14 * density) i to d else null
                }.minByOrNull { it.second }?.first
                select(hit?.let { graph.notes[it].path })
            },
    ) {
        size = this.size
        val cam = camera()
        val projected = graph.points.map { cam.project(it) }
        val focus = selectedIndex?.let { (graph.neighbours[it] + it).toSet() } ?: emptySet()
        when (graph.layout) {
            AtlasLayout.Orbit -> drawSphere(cam, accent, theme.dark)
            AtlasLayout.Clusters -> drawClusters(graph, cam, theme, measurer)
            AtlasLayout.Canopy -> drawTrunk(graph, cam, projected, accent, theme, measurer)
        }
        if (orbit) {
            drawLinks(graph, cam, projected, selectedIndex, accent, theme.dark, front = false, density = density) { i, d -> radius(i, d) }
            drawNodes(graph, projected, selectedIndex, focus, accent, theme, front = false) { i, d -> radius(i, d) }
            drawLinks(graph, cam, projected, selectedIndex, accent, theme.dark, front = true, density = density) { i, d -> radius(i, d) }
            drawNodes(graph, projected, selectedIndex, focus, accent, theme, front = true) { i, d -> radius(i, d) }
        } else {
            drawLinks(graph, cam, projected, selectedIndex, accent, theme.dark, front = null, density = density) { i, d -> radius(i, d) }
            drawNodes(graph, projected, selectedIndex, focus, accent, theme, front = null) { i, d -> radius(i, d) }
        }
        // Sections of the selected memory sprout as small branches.
        val occupied = mutableListOf<Rect>()
        for (branch in graph.branches) {
            if (branch.note != selectedIndex) continue
            val p = cam.project(branch.point)
            val from = projected[branch.note]
            drawLine(accent.copy(alpha = 0.62f), Offset(from.x.toFloat(), from.y.toFloat()), Offset(p.x.toFloat(), p.y.toFloat()), 1.2f * density, pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 4f)))
            drawRoundRect(accent, Offset(p.x.toFloat() - 3 * density, p.y.toFloat() - 3 * density), Size(6 * density, 6 * density), CornerRadius(2 * density))
            val label = measurer.measure(branch.heading, TextStyle(fontSize = 11.sp, fontWeight = FontWeight.Medium, color = theme.text))
            val box = Rect(Offset(p.x.toFloat() + 6 * density, p.y.toFloat() - label.size.height / 2f), Size(label.size.width.toFloat(), label.size.height.toFloat()))
            if (occupied.none { it.overlaps(box) }) {
                drawText(label, topLeft = box.topLeft)
                occupied += box
            }
        }
        drawLabels(graph, projected, selectedIndex, focus, theme, measurer, occupied, cam.zoom, density) { i, d -> radius(i, d) }
    }
}

private fun DrawScope.drawSphere(cam: AtlasCamera, accent: Color, dark: Boolean) {
    val center = Offset(size.width / 2, size.height / 2)
    val radius = (cam.sphere * 1.038).toFloat()
    drawCircle(
        Brush.radialGradient(
            listOf(accent.copy(alpha = if (dark) 0.10f else 0.04f), accent.copy(alpha = if (dark) 0.16f else 0.09f), accent.copy(alpha = if (dark) 0.26f else 0.18f)),
            center = Offset(center.x - radius * 0.35f, center.y - radius * 0.45f), radius = radius * 1.6f,
        ),
        radius, center,
    )
    val front = Path()
    val back = Path()
    for (ring in 0 until 11) {
        var last: V3? = null
        for (step in 0..72) {
            val angle = step * 2 * Math.PI / 72
            val lat = if (ring < 6) angle else (ring - 8) * Math.PI / 6
            val lon = if (ring < 6) ring * Math.PI / 6 else angle
            val p = cam.project(V3(kotlin.math.cos(lat) * kotlin.math.cos(lon), kotlin.math.sin(lat), kotlin.math.cos(lat) * kotlin.math.sin(lon)))
            last?.let { q ->
                val path = if (q.z + p.z >= 0) front else back
                path.moveTo(q.x.toFloat(), q.y.toFloat())
                path.lineTo(p.x.toFloat(), p.y.toFloat())
            }
            last = p
        }
    }
    drawPath(back, accent.copy(alpha = if (dark) 0.07f else 0.06f), style = Stroke(1.2f))
    drawPath(front, accent.copy(alpha = if (dark) 0.20f else 0.15f), style = Stroke(1.4f))
    drawCircle(accent.copy(alpha = if (dark) 0.42f else 0.32f), radius, center, style = Stroke(2f))
}

private val kindTitles = mapOf("profile" to "Profile", "project" to "Projects", "knowledge" to "Knowledge", "journal" to "Journal")

private fun DrawScope.drawClusters(graph: AtlasGraph, cam: AtlasCamera, theme: Theme, measurer: TextMeasurer) {
    for (region in graph.clusters) {
        val c = cam.project(region.center)
        val r = (region.extentX * cam.flatW).toFloat() + 10 * cam.density
        val kind = theme.kind(region.name)
        val center = Offset(c.x.toFloat(), c.y.toFloat())
        drawCircle(kind.copy(alpha = if (theme.dark) 0.11f else 0.07f), r, center)
        drawCircle(kind.copy(alpha = if (theme.dark) 0.38f else 0.28f), r, center, style = Stroke(1.5f))
        val title = measurer.measure("${kindTitles[region.name] ?: region.name} · ${region.members.size}", TextStyle(fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = kind))
        drawText(title, topLeft = Offset(center.x - title.size.width / 2f, center.y - r - title.size.height - 4 * cam.density))
    }
}

private fun DrawScope.drawTrunk(graph: AtlasGraph, cam: AtlasCamera, projected: List<V3>, accent: Color, theme: Theme, measurer: TextMeasurer) {
    val d = cam.density
    val vault = cam.project(graph.vault)
    val base = Offset(vault.x.toFloat(), vault.y.toFloat())
    val dash = PathEffect.dashPathEffect(floatArrayOf(3 * d, 4 * d))
    for (root in graph.roots) {
        val p = projected[root]
        drawLine(theme.secondaryText.copy(alpha = 0.4f), base, Offset(p.x.toFloat(), p.y.toFloat()), 1.2f * d, StrokeCap.Round, dash)
    }
    graph.shelf?.let { shelf ->
        val c = cam.project(shelf.center)
        val w = (shelf.extentX * cam.flatW).toFloat() + 16 * d
        val h = (shelf.extentY * cam.flatH).toFloat() + 16 * d
        val box = Rect(Offset(c.x.toFloat() - w, c.y.toFloat() - h), Size(2 * w, 2 * h))
        drawRoundRect(theme.text.copy(alpha = 0.035f), box.topLeft, box.size, CornerRadius(12 * d))
        drawRoundRect(theme.text.copy(alpha = 0.12f), box.topLeft, box.size, CornerRadius(12 * d), Stroke(1.2f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(4 * d, 4 * d))))
        val label = measurer.measure("Not yet linked · ${shelf.members.size}", TextStyle(fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = theme.secondaryText))
        drawText(label, topLeft = Offset(box.left + 10 * d, box.top - label.size.height - 2 * d))
    }
    val badgeText = measurer.measure("Memories", TextStyle(fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = accent))
    val bw = badgeText.size.width + 20 * d
    val bh = 24 * d
    val topLeft = Offset(base.x - bw / 2, base.y - bh / 2)
    drawRoundRect(accent.copy(alpha = 0.14f), topLeft, Size(bw, bh), CornerRadius(bh / 2))
    drawRoundRect(accent.copy(alpha = 0.55f), topLeft, Size(bw, bh), CornerRadius(bh / 2), Stroke(1.2f))
    drawText(badgeText, topLeft = Offset(base.x - badgeText.size.width / 2f, base.y - badgeText.size.height / 2f))
}

private fun DrawScope.drawLinks(
    graph: AtlasGraph,
    cam: AtlasCamera,
    f: List<V3>,
    selected: Int?,
    accent: Color,
    dark: Boolean,
    front: Boolean?,
    density: Float,
    radius: (Int, Double) -> Float,
) {
    val quiet = Path()
    val lit = Path()
    val quietHeads = Path()
    val litHeads = Path()
    val arrows = graph.links.size <= 320
    fun head(path: Path, node: Int, dx: Double, dy: Double) {
        val length = hypot(dx, dy)
        if (length < 0.001) return
        val ux = dx / length
        val uy = dy / length
        val size = (if (graph.notes.size > 250) 5.0 else 7.0) * density
        val c = f[node]
        val r = radius(node, c.z) + 1.5 * density
        val tipX = c.x - ux * r
        val tipY = c.y - uy * r
        val bx = tipX - ux * size
        val by = tipY - uy * size
        path.moveTo(tipX.toFloat(), tipY.toFloat())
        path.lineTo((bx - uy * size * 0.5).toFloat(), (by + ux * size * 0.5).toFloat())
        path.lineTo((bx + uy * size * 0.5).toFloat(), (by - ux * size * 0.5).toFloat())
        path.close()
    }
    for (link in graph.links) {
        val a = link.a
        val b = link.b
        val emphasised = selected != null && (a == selected || b == selected)
        val line = Path()
        var empty = true
        val pa = f[a]
        val pb = f[b]
        var intoB: Pair<Double, Double>
        var intoA: Pair<Double, Double>
        when {
            graph.layout == AtlasLayout.Orbit -> {
                // Follow the great circle so links hug the sphere instead of cutting through it.
                val va = graph.points[a]
                val vb = graph.points[b]
                val omega = acos((va dot vb).coerceIn(-1.0, 1.0))
                val steps = max(2, (omega * 9).toInt())
                val arc = (0..steps).map { s ->
                    val t = s.toDouble() / steps
                    val v = if (sin(omega) < 1e-4) (va + (vb - va) * t + V3(0.0, 1e-3, 0.0)).normalized()
                    else (va * sin((1 - t) * omega) + vb * sin(t * omega)) / sin(omega)
                    cam.project(v * 1.01)
                }
                for (s in 1..steps) {
                    if (front != null && ((arc[s - 1].z + arc[s].z) >= 0) != front) continue
                    line.moveTo(arc[s - 1].x.toFloat(), arc[s - 1].y.toFloat())
                    line.lineTo(arc[s].x.toFloat(), arc[s].y.toFloat())
                    empty = false
                }
                intoB = (arc[steps].x - arc[steps - 1].x) to (arc[steps].y - arc[steps - 1].y)
                intoA = (arc[0].x - arc[1].x) to (arc[0].y - arc[1].y)
            }
            graph.layout == AtlasLayout.Canopy && link.tree -> {
                val mid = (pa.y + pb.y) / 2
                line.moveTo(pa.x.toFloat(), pa.y.toFloat())
                line.cubicTo(pa.x.toFloat(), mid.toFloat(), pb.x.toFloat(), mid.toFloat(), pb.x.toFloat(), pb.y.toFloat())
                empty = false
                intoB = 0.0 to (pb.y - mid)
                intoA = 0.0 to (pa.y - mid)
            }
            else -> {
                // A gentle bow keeps crossing links apart and shows direction.
                val bow = if (graph.layout == AtlasLayout.Canopy) 0.22 else 0.12
                val cx = (pa.x + pb.x) / 2 - (pb.y - pa.y) * bow
                val cy = (pa.y + pb.y) / 2 + (pb.x - pa.x) * bow
                line.moveTo(pa.x.toFloat(), pa.y.toFloat())
                line.quadraticTo(cx.toFloat(), cy.toFloat(), pb.x.toFloat(), pb.y.toFloat())
                empty = false
                intoB = (pb.x - cx) to (pb.y - cy)
                intoA = (pa.x - cx) to (pa.y - cy)
            }
        }
        if (empty) continue
        (if (emphasised) lit else quiet).addPath(line)
        if (!(arrows || emphasised) || hypot(pb.x - pa.x, pb.y - pa.y) <= 24 * density) continue
        for ((node, along, wanted) in listOf(Triple(b, intoB, link.forward), Triple(a, intoA, link.backward))) {
            if (!wanted || (front != null && (f[node].z >= 0) != front)) continue
            head(if (emphasised) litHeads else quietHeads, node, along.first, along.second)
        }
    }
    val dense = (260.0 / max(graph.links.size, 1)).coerceIn(0.2, 1.0)
    var strength = (if (selected == null) (if (dark) 0.66 else 0.58) else 0.14) * dense
    if (front == false) strength *= 0.35
    val width = (if (graph.notes.size > 250) 0.9f else 1.35f) * density
    drawPath(quiet, accent.copy(alpha = strength.toFloat()), style = Stroke(width, cap = StrokeCap.Round))
    drawPath(quietHeads, accent.copy(alpha = strength.toFloat()))
    drawPath(lit, accent.copy(alpha = if (front == false) 0.06f else 0.2f), style = Stroke(6 * density, cap = StrokeCap.Round))
    drawPath(lit, accent.copy(alpha = if (front == false) 0.45f else 1f), style = Stroke(2.2f * density, cap = StrokeCap.Round))
    drawPath(litHeads, accent.copy(alpha = if (front == false) 0.45f else 1f))
}

private fun DrawScope.drawNodes(
    graph: AtlasGraph,
    f: List<V3>,
    selected: Int?,
    focus: Set<Int>,
    accent: Color,
    theme: Theme,
    front: Boolean?,
    radius: (Int, Double) -> Float,
) {
    val bounds = Rect(Offset(-60f, -60f), Size(size.width + 120f, size.height + 120f))
    val order = f.indices.filter { (front == null || (f[it].z >= 0) == front) && bounds.contains(Offset(f[it].x.toFloat(), f[it].y.toFloat())) }
        .sortedBy { f[it].z }
    for (i in order) {
        val p = Offset(f[i].x.toFloat(), f[i].y.toFloat())
        val r = radius(i, f[i].z)
        val dimmed = selected != null && i !in focus
        var strength = if (dimmed) 0.3 else 1.0
        if (graph.layout == AtlasLayout.Orbit) strength *= 0.6 + 0.4 * (f[i].z + 1) / 2
        if (i == selected) {
            drawCircle(accent.copy(alpha = 0.2f), r + 8 * density, p)
            drawCircle(accent, r + 3.5f * density, p, style = Stroke(2 * density))
        }
        drawCircle(theme.kind(graph.notes[i].type).copy(alpha = strength.toFloat()), r, p)
        drawCircle(theme.surface.copy(alpha = if (dimmed) 0.5f else 0.95f), r, p, style = Stroke(if (r > 4 * density) 1.5f * density else density))
    }
}

private fun DrawScope.drawLabels(
    graph: AtlasGraph,
    f: List<V3>,
    selected: Int?,
    focus: Set<Int>,
    theme: Theme,
    measurer: TextMeasurer,
    occupied: MutableList<Rect>,
    zoom: Double,
    density: Float,
    radius: (Int, Double) -> Float,
) {
    val bounds = Rect(Offset.Zero, size)
    val n = graph.notes.size
    for (i in f.indices) {
        if (graph.layout == AtlasLayout.Orbit && f[i].z <= -0.05) continue
        if (selected != null && i !in focus) continue
        val r = radius(i, f[i].z) + density
        occupied += Rect(Offset(f[i].x.toFloat() - r, f[i].y.toFloat() - r), Size(2 * r, 2 * r))
    }
    val budget = if (n <= 30) n else min(40, 10 + (zoom * 10).toInt())
    val rest = f.indices.filter {
        it != selected && (selected == null || it in focus) && (graph.layout != AtlasLayout.Orbit || f[it].z > -0.05) &&
            bounds.contains(Offset(f[it].x.toFloat(), f[it].y.toFloat()))
    }.sortedWith(compareByDescending<Int> { graph.degree[it] }.thenByDescending { f[it].z }.thenBy { it })
    var drawn = 0
    for (i in listOfNotNull(selected) + rest) {
        val important = i == selected
        if (!important && drawn >= budget) break
        val full = graph.notes[i].title
        val title = if (full.length > 26) full.take(25) + "…" else full
        val text: TextLayoutResult = measurer.measure(
            title,
            TextStyle(fontSize = if (important) 13.sp else 11.5.sp, fontWeight = if (important) FontWeight.SemiBold else FontWeight.Medium, color = theme.text),
        )
        val p = f[i]
        val r = radius(i, p.z) + (if (important) 6 else 4) * density
        val w = text.size.width + 14 * density
        val h = text.size.height + 6 * density
        val x = p.x.toFloat()
        val y = p.y.toFloat()
        val options = listOf(
            Rect(Offset(x - w / 2, y + r), Size(w, h)),
            Rect(Offset(x + r, y - h / 2), Size(w, h)),
            Rect(Offset(x - r - w, y - h / 2), Size(w, h)),
            Rect(Offset(x - w / 2, y - r - h), Size(w, h)),
        )
        val candidates = if (important) options else options.drop(1) + options.first()
        var chosen = candidates.firstOrNull { box -> box.left >= 0 && box.top >= 0 && box.right <= size.width && box.bottom <= size.height && occupied.none { it.overlaps(box) } }
        if (chosen == null && important) {
            val box = candidates.first()
            chosen = box.translate((-box.left + 4f).coerceAtLeast(0f) + min(0f, size.width - 4f - box.right), (-box.top + 4f).coerceAtLeast(0f) + min(0f, size.height - 4f - box.bottom))
        }
        val box = chosen ?: continue
        drawRoundRect(theme.surface.copy(alpha = if (important) 0.96f else 0.86f), box.topLeft, box.size, CornerRadius(h / 2))
        if (important) drawRoundRect(theme.primary, box.topLeft, box.size, CornerRadius(h / 2), Stroke(1.2f * density))
        drawText(text, topLeft = Offset(box.center.x - text.size.width / 2f, box.center.y - text.size.height / 2f))
        occupied += box.inflate(2f)
        drawn++
    }
}
