package com.editr.android.ui

import com.editr.android.data.NoteRow
import com.editr.android.data.Section
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/*
 * The Atlas layouts, ported from the Mac (macos/EditR/Views/AtlasPlot.swift) so the phone shows
 * the same shapes: Orbit puts memories on a globe with folders as caps, Canopy grows a tree along
 * links, Clusters groups memories by kind. Keep the two in step when either changes.
 */

data class V3(val x: Double, val y: Double, val z: Double) {
    operator fun plus(o: V3) = V3(x + o.x, y + o.y, z + o.z)
    operator fun minus(o: V3) = V3(x - o.x, y - o.y, z - o.z)
    operator fun times(k: Double) = V3(x * k, y * k, z * k)
    operator fun div(k: Double) = V3(x / k, y / k, z / k)
    infix fun dot(o: V3) = x * o.x + y * o.y + z * o.z
    infix fun cross(o: V3) = V3(y * o.z - z * o.y, z * o.x - x * o.z, x * o.y - y * o.x)
    val length get() = sqrt(this dot this)
    fun normalized() = if (length > 1e-12) this / length else this

    companion object {
        val Zero = V3(0.0, 0.0, 0.0)
    }
}

enum class AtlasLayout(val title: String, val hint: String) {
    Orbit("Orbit", "Drag to turn the globe, pinch to zoom, tap a memory"),
    Canopy("Canopy", "Each branch grows from the memory it links to"),
    Clusters("Clusters", "Grouped by kind of memory"),
}

private val kindOrder = listOf("profile", "project", "knowledge", "journal")
private fun kindRank(type: String) = kindOrder.indexOf(type).let { if (it < 0) "9$type" else "$it" }

class AtlasGraph(val notes: List<NoteRow>, raw: List<Pair<String, String>>, val layout: AtlasLayout, sections: List<Section>) {
    class Link(val a: Int, val b: Int, var forward: Boolean, var backward: Boolean, var tree: Boolean = false)
    class Region(val name: String, val members: List<Int>, val center: V3, val extentX: Double, val extentY: Double)
    class Branch(val note: Int, val heading: String, val count: Int, val point: V3)

    val points: Array<V3>
    val links: List<Link>
    val degree: IntArray
    val neighbours: Array<MutableList<Int>>
    val clusters: List<Region>
    val roots: List<Int>
    val shelf: Region?
    val vault: V3
    val branches: List<Branch>

    init {
        val n = notes.size
        val index = HashMap<String, Int>()
        notes.forEachIndexed { i, note -> index.putIfAbsent(note.path, i) }
        val list = mutableListOf<Link>()
        val pairs = HashMap<Long, Int>()
        val degree = IntArray(n)
        val neighbours = Array(n) { mutableListOf<Int>() }
        val outgoing = Array(n) { mutableListOf<Int>() }
        for ((from, to) in raw) {
            val s = index[from] ?: continue
            val t = index[to] ?: continue
            if (s == t) continue
            val key = min(s, t).toLong() * 1_000_003L + max(s, t)
            val k = pairs[key]
            if (k != null) {
                if (list[k].a == s) list[k].forward = true else list[k].backward = true
            } else {
                pairs[key] = list.size
                list += Link(s, t, forward = true, backward = false)
                degree[s]++
                degree[t]++
                neighbours[s] += t
                neighbours[t] += s
            }
            outgoing[s] += t
        }
        val hubFirst = Comparator<Int> { a, b -> if (degree[a] != degree[b]) degree[b] - degree[a] else a - b }
        val folderOf = notes.map { it.path.substringBeforeLast('/', "") }
        val locations = Array(n) { V3.Zero }
        val clusters = mutableListOf<Region>()
        var roots = listOf<Int>()
        var shelf: Region? = null
        var vault = V3(0.0, -0.9, 0.0)
        val parent = arrayOfNulls<Int>(n)

        when (layout) {
            AtlasLayout.Orbit -> {
                // Each folder claims the free sphere points nearest its anchor, so folders read as caps.
                val sphere = Array(n) { fibonacci(it, n) }
                val groups = (0 until n).groupBy { folderOf[it] }
                val names = groups.keys.sorted()
                val taken = BooleanArray(n)
                val bySize = names.sortedWith(compareBy<String>({ -groups[it]!!.size }, { it }))
                for (name in bySize) {
                    val anchor = fibonacci(names.indexOf(name), names.size)
                    val free = (0 until n).filter { !taken[it] }.sortedByDescending { sphere[it] dot anchor }
                    groups[name]!!.sortedWith(hubFirst).zip(free).forEach { (member, slot) ->
                        locations[member] = sphere[slot]
                        taken[slot] = true
                    }
                }
            }
            AtlasLayout.Clusters -> {
                val groups = (0 until n).groupBy { notes[it].type }
                val kinds = groups.keys.sortedBy { kindRank(it) }
                val largest = (groups.values.maxOfOrNull { it.size } ?: 1).toDouble()
                val ring = if (kinds.size > 1) 0.55 else 0.0
                val room = if (kinds.size > 1) ring * sin(PI / kinds.size) * 0.94 else 0.8
                kinds.forEachIndexed { g, kind ->
                    val members = groups[kind]!!.sortedWith(hubFirst)
                    val angle = 2 * PI * g / kinds.size - PI / 2
                    val center = V3(ring * cos(angle), ring * sin(angle), 0.0)
                    val radius = min(room, 0.11 + 0.3 * sqrt(members.size / largest))
                    members.forEachIndexed { k, i ->
                        val r = if (members.size == 1) 0.0 else radius * 0.84 * sqrt((k + 0.5) / members.size)
                        val a = k * 2.399963
                        locations[i] = center + V3(r * cos(a), r * sin(a), 0.0)
                    }
                    clusters += Region(kind, members, center, radius, radius)
                }
            }
            AtlasLayout.Canopy -> {
                // A link from a child to its parent forms a branch. Breadth-first search picks one parent.
                val children = Array(n) { mutableListOf<Int>() }
                val hasParent = BooleanArray(n)
                for (child in 0 until n) for (target in outgoing[child]) {
                    children[target] += child
                    hasParent[child] = true
                }
                val level = IntArray(n)
                val seen = BooleanArray(n)
                val order = mutableListOf<Int>()
                val forest = mutableListOf<Int>()
                fun grow(root: Int) {
                    seen[root] = true
                    forest += root
                    val queue = ArrayDeque(listOf(root))
                    while (queue.isNotEmpty()) {
                        val node = queue.removeFirst()
                        order += node
                        for (child in children[node]) if (!seen[child]) {
                            seen[child] = true
                            parent[child] = node
                            level[child] = level[node] + 1
                            queue.addLast(child)
                        }
                    }
                }
                for (i in 0 until n) if (!hasParent[i]) grow(i)
                for (i in 0 until n) if (!seen[i]) grow(i)
                val kids = Array(n) { mutableListOf<Int>() }
                for (node in order) parent[node]?.let { kids[it] += node }
                val leaves = IntArray(n) { 1 }
                for (node in order.reversed()) if (kids[node].isNotEmpty()) leaves[node] = kids[node].sumOf { leaves[it] }
                // Memories with no links rest on a shelf. Linked roots stay in the canopy row.
                val trees = forest.filter { kids[it].isNotEmpty() || degree[it] > 0 }
                val singles = forest.filter { kids[it].isEmpty() && degree[it] == 0 }
                roots = trees
                val start = DoubleArray(n)
                var cursor = 0.0
                for (root in trees) {
                    start[root] = cursor
                    cursor += leaves[root] + 0.6
                }
                for (node in order) if (kids[node].isNotEmpty()) {
                    var next = start[node]
                    for (child in kids[node]) {
                        start[child] = next
                        next += leaves[child]
                    }
                }
                val width = max(cursor - 0.6, 1.0)
                val unit = min(1.9 / width, 0.34)
                val deepest = order.filter { parent[it] != null }.maxOfOrNull { level[it] } ?: 0
                val perRow = if (singles.isEmpty()) 1 else min(singles.size, max(8, ceil(sqrt(singles.size * 4.0)).toInt()))
                val rows = (singles.size + perRow - 1) / perRow
                val shelfTop = if (trees.isEmpty()) 0.0 else deepest + 1.15
                val span = if (singles.isEmpty()) deepest.toDouble() else shelfTop + max(rows - 1, 0) * 0.55
                val k = if (span == 0.0) 0.0 else min(1.45 / span, 0.5)
                val top = -0.58 + (1.45 - span * k) / 2
                vault = V3(0.0, max(-0.94, top - 0.34), 0.0)
                for (node in order) if (parent[node] != null || kids[node].isNotEmpty()) {
                    val center = start[node] + leaves[node] / 2.0
                    locations[node] = V3((center - width / 2) * unit, top + level[node] * k, 0.0)
                }
                val shelfUnit = min(1.9 / perRow, 0.22)
                singles.forEachIndexed { j, node ->
                    val row = j / perRow
                    val inRow = min(perRow, singles.size - row * perRow)
                    val x = ((j % perRow) - (inRow - 1) / 2.0) * shelfUnit
                    locations[node] = V3(x, top + (shelfTop + row * 0.55) * k, 0.0)
                }
                if (singles.isNotEmpty()) {
                    val y0 = top + shelfTop * k
                    val y1 = top + (shelfTop + (rows - 1) * 0.55) * k
                    shelf = Region("Unbranched", singles, V3(0.0, (y0 + y1) / 2, 0.0), (perRow - 1) / 2.0 * shelfUnit, (y1 - y0) / 2)
                }
                for (link in list) if (parent[link.a] == link.b || parent[link.b] == link.a) link.tree = true
            }
        }
        // Topic sections fan out around their note, outward from the centre.
        val branches = mutableListOf<Branch>()
        for ((path, items) in sections.groupBy { it.path }) {
            val i = index[path] ?: continue
            val p = locations[i]
            val count = items.size.toDouble()
            items.forEachIndexed { k, item ->
                val spread = if (count == 1.0) 0.0 else k / (count - 1) - 0.5
                val point = when (layout) {
                    AtlasLayout.Orbit -> {
                        val normal = if (p.length > 1e-6) p.normalized() else V3(0.0, 0.0, 1.0)
                        val helper = if (abs(normal.y) < 0.9) V3(0.0, 1.0, 0.0) else V3(1.0, 0.0, 0.0)
                        val u = (normal cross helper).normalized()
                        val v = normal cross u
                        val angle = 2 * PI * k / max(count, 1.0)
                        val r = 0.13 + 0.01 * count
                        (normal + (u * cos(angle) + v * sin(angle)) * r).normalized() * 1.06
                    }
                    AtlasLayout.Clusters -> {
                        val out = if (hypot(p.x, p.y) > 1e-6) atan2(p.y, p.x) else -PI / 2
                        val angle = out + spread * min(PI * 1.4, 0.45 * count)
                        val r = 0.09 + 0.004 * count
                        p + V3(r * cos(angle), r * sin(angle), 0.0)
                    }
                    AtlasLayout.Canopy -> p + V3(spread * min(0.5, 0.07 * count), 0.13, 0.0)
                }
                branches += Branch(i, item.heading, item.count, point)
            }
        }
        this.points = locations
        this.links = list
        this.degree = degree
        this.neighbours = neighbours
        this.clusters = clusters
        this.roots = roots
        this.shelf = shelf
        this.vault = vault
        this.branches = branches
    }

    companion object {
        fun fibonacci(i: Int, n: Int): V3 {
            val y = 1 - 2 * (i + 0.5) / max(n, 1)
            val r = sqrt(max(0.0, 1 - y * y))
            val a = i * PI * (3 - sqrt(5.0))
            return V3(r * cos(a), y, r * sin(a))
        }
    }
}

/** Maps layout coordinates to the canvas. Orbit treats the pan as a rotation. Pan is in dp. */
class AtlasCamera(val width: Float, val height: Float, val layout: AtlasLayout, val zoom: Double, val panX: Double, val panY: Double, val density: Float) {
    val sphere: Double get() = min(width * 0.44, height * 0.36) * zoom
    val flatW: Double get() = if (layout == AtlasLayout.Canopy) width * 0.46 * zoom else min(width, height) * 0.47 * zoom
    val flatH: Double get() = if (layout == AtlasLayout.Canopy) height * 0.40 * zoom else min(width, height) * 0.47 * zoom
    val angleA get() = panX * 0.009 + 0.38
    val angleB get() = panY * 0.009 - 0.22

    /** x and y in pixels, and depth (-1 back to 1 front) for Orbit. */
    fun project(v: V3): V3 {
        if (layout != AtlasLayout.Orbit) {
            return V3(width / 2 + v.x * flatW + panX * density, height / 2 + v.y * flatH + panY * density, 0.0)
        }
        val a = angleA
        val b = angleB
        val x = v.x * cos(a) + v.z * sin(a)
        val z = v.z * cos(a) - v.x * sin(a)
        val y = v.y * cos(b) - z * sin(b)
        val depth = v.y * sin(b) + z * cos(b)
        val p = 3.8 / (3.8 - depth)
        return V3(width / 2 + x * sphere * p, height / 2 + y * sphere * p, depth)
    }
}

/** Orbit's spin after a flick: it starts at the flick's speed and slows under friction (as on the Mac). */
class OrbitCoast(vx: Double, vy: Double, momentum: Double = 0.5) {
    var speedX = vx.coerceIn(-3000.0, 3000.0)
        private set
    var speedY = vy.coerceIn(-3000.0, 3000.0)
        private set
    private val fade = 0.12 + momentum.coerceIn(0.1, 1.0) * 1.1
    val worth get() = hypot(speedX, speedY) > 60
    val stopped get() = hypot(speedX, speedY) < 8

    /** Moves on by [seconds] and returns how far, in dp. */
    fun advance(seconds: Double): Pair<Double, Double> {
        val dt = seconds.coerceIn(0.0, 0.05)
        val step = speedX * dt to speedY * dt
        val friction = exp(-dt / fade)
        speedX *= friction
        speedY *= friction
        return step
    }
}
