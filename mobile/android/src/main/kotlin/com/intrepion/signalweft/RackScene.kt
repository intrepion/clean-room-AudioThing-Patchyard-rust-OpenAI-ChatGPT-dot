package com.intrepion.signalweft

import kotlin.math.abs
import kotlin.math.max

data class Point(val x: Float, val y: Float)
data class SceneNode(val id: Int, val module: RackModule, val point: Point)
data class SceneCable(val from: Int, val output: Int, val to: Int, val input: Int)

data class RackScene(
    val nodes: List<SceneNode>,
    val cables: List<SceneCable>,
    val selected: Int? = null,
    val nextId: Int = 3,
) {
    companion object {
        const val WIDTH = 0.38f
        const val HEIGHT = 0.265f
        fun starter(catalog: List<RackModule> = RackEngine.catalog()): RackScene {
            val sine = catalog.single { it.name == "Sine oscillator" }
            val monitor = catalog.single { it.name == "Stereo monitor" }
            return RackScene(
                listOf(SceneNode(1, sine, Point(0.07f, 0.10f)), SceneNode(2, monitor, Point(0.55f, 0.10f))),
                listOf(SceneCable(1, 0, 2, 0), SceneCable(1, 0, 2, 1)),
            )
        }
    }

    fun node(id: Int): SceneNode? = nodes.firstOrNull { it.id == id }
    fun hit(point: Point): SceneNode? = nodes.lastOrNull {
        point.x in it.point.x..(it.point.x + WIDTH) && point.y in it.point.y..(it.point.y + HEIGHT)
    }
    fun port(id: Int, index: Int, output: Boolean): Point? {
        val node = node(id) ?: return null
        val count = if (output) node.module.outputs else node.module.inputs
        if (index !in 0 until count) return null
        return Point(node.point.x + if (output) WIDTH - 0.02f else 0.02f,
            node.point.y + 0.105f + index * 0.13f / max(1, count - 1))
    }

    /** Rebuild on a detached engine; caller retains ownership. */
    fun configure(engine: RackEngine): Boolean = configureMapped(engine) != null
    private fun configureMapped(engine: RackEngine): Map<Int,Int>? {
        if (!engine.clear()) return null
        val ids = mutableMapOf<Int, Int>()
        for (node in nodes) {
            if (ids.containsKey(node.id)) return null
            ids[node.id] = engine.add(node.module.code) ?: return null
        }
        for (edge in cables) {
            val from = ids[edge.from] ?: return null
            val to = ids[edge.to] ?: return null
            if (!engine.connect(from, edge.output, to, edge.input)) return null
        }
        return ids
    }
    fun inspectBuffering(sceneId:Int,rate:Int=48000): DeclaredBuffering =
        runCatching {
            RackEngine(rate).use { engine ->
                val ids=configureMapped(engine) ?: return@use DeclaredBuffering.Unavailable
                val id=ids[sceneId] ?: return@use DeclaredBuffering.Unavailable
                engine.declaredBuffering(id)
            }
        }.getOrDefault(DeclaredBuffering.Unavailable)

    private fun verified(): RackScene? = RackEngine(48000).use { if (configure(it)) this else null }

    fun add(module: RackModule): RackScene? {
        if (nodes.size >= 6 || nextId == Int.MAX_VALUE) return null
        val position = (0 until 6).map {
            Point(if (it % 2 == 0) 0.07f else 0.55f, 0.10f + (it / 2) * 0.29f)
        }.firstOrNull { point ->
            nodes.all { abs(it.point.x - point.x) >= WIDTH || abs(it.point.y - point.y) >= HEIGHT }
        } ?: return null
        return copy(nodes = nodes + SceneNode(nextId, module, position), selected = nextId, nextId = nextId + 1).verified()
    }
    fun remove(id: Int): RackScene? {
        if (node(id) == null) return null
        return copy(nodes = nodes.filterNot { it.id == id }, cables = cables.filterNot { it.from == id || it.to == id },
            selected = selected.takeUnless { it == id }).verified()
    }
    fun connect(edge: SceneCable): RackScene? {
        if (cables.size >= 64 || edge in cables || port(edge.from, edge.output, true) == null ||
            port(edge.to, edge.input, false) == null) return null
        return copy(cables = cables + edge).verified()
    }
    fun disconnect(edge: SceneCable): RackScene? =
        if (edge in cables) copy(cables = cables - edge).verified() else null

    fun move(id: Int, point: Point): RackScene? {
        if (node(id) == null || !point.x.isFinite() || !point.y.isFinite()) return null
        val bounded = Point(point.x.coerceIn(0.02f, 1f - WIDTH - 0.02f),
            point.y.coerceIn(0.08f, 1f - HEIGHT - 0.02f))
        return copy(nodes = nodes.map { if (it.id == id) it.copy(point = bounded) else it }, selected = id)
    }
}
