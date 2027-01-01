package com.intrepion.signalweft

import kotlin.math.abs

fun main() {
    val catalog = RackEngine.catalog()
    var scene = RackScene.starter(catalog)
    check(scene.nodes.size == 2 && scene.cables.size == 2)
    check(scene.hit(Point(.1f,.2f))?.id == 1)
    check(scene.hit(Point(.01f,.01f)) == null && scene.port(1, 5, true) == null)
    scene = scene.add(catalog.single { it.name == "Gain / mute" })!!
    val added = scene.selected!!
    val before = scene
    check(scene.connect(SceneCable(added,0,added,0)) == null && scene == before)
    check(scene.connect(scene.cables.first()) == null)
    scene = scene.connect(SceneCable(1,0,added,0))!!
    scene = scene.connect(SceneCable(added,0,2,0))!!
    check(scene.move(added,Point(Float.NaN,1f)) == null)
    scene = scene.move(added,Point(10f,-10f))!!
    check(scene.node(added)!!.point == Point(1f-RackScene.WIDTH-.02f,.08f))
    for (node in scene.nodes) for (out in listOf(false,true)) {
        for (index in 0 until if (out) node.module.outputs else node.module.inputs) {
            val port = scene.port(node.id,index,out)!!
            check(port.x in 0f..1f && port.y in 0f..1f)
        }
    }
    scene = scene.remove(added)!!
    check(scene.cables.size == 2 && scene.selected == null)
    scene = scene.disconnect(scene.cables.last())!!
    RackEngine(48000).use { engine ->
        check(scene.configure(engine))
        val buffer = RackEngine.buffer(777)
        check(engine.monitor(.1) && engine.render(buffer,777))
        check((0 until 777).any { abs(buffer.getFloat(it*8)) > .05 })
        check((0 until 777).all { buffer.getFloat(it*8+4) == 0f })
    }
    var inspect=RackScene.starter(catalog)
    inspect=inspect.add(catalog.single { it.name=="Gain / mute" })!!
    val removed=inspect.selected!!
    inspect=inspect.remove(removed)!!
    inspect=inspect.add(catalog.single { it.name=="Stereo spectral band" })!!
    val band=inspect.selected!!
    check(band>removed && inspect.inspectBuffering(band)==DeclaredBuffering.Disconnected)
    inspect=inspect.connect(SceneCable(1,0,band,0))!!
    check(inspect.inspectBuffering(band)==DeclaredBuffering.Known(1024,1024))
    check(inspect.inspectBuffering(removed)==DeclaredBuffering.Unavailable)
    check(inspect.inspectBuffering(band,1)==DeclaredBuffering.Unavailable)
    check(inspect.inspectBuffering(band).description(48000)=="Declared 1024–1024 frames at 48000 Hz")
    println("Kotlin native rack geometry and transactional edits verified: selection, named ports, bounds, rejection, removal, and actual edited rendering")
}
