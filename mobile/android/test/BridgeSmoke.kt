package com.intrepion.signalweft

import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs

fun main() {
    check(runCatching { RackEngine(1) }.isFailure)
    val catalog = RackEngine.catalog()
    check(catalog.size > 50 && catalog.map { it.name }.distinct().size == catalog.size)
    val sine = catalog.single { it.name == "Sine oscillator" }
    val stereo = catalog.single { it.name == "Stereo monitor" }
    check(sine.outputs > 0 && stereo.inputs == 2)
    val output = RackEngine.buffer(777)
    val second = RackEngine.buffer(777)
    RackEngine(48000).use { engine ->
        RackEngine(48000).use { independent ->
            check(engine.render(output, 777))
            check((0 until 1554).all { output.getFloat(it * 4) == 0f })
            check(engine.monitor(0.1) && !engine.monitor(0.21) && !engine.monitor(Double.NaN))
            check(engine.render(output, 777) && independent.render(second, 777))
            check((0 until 1554).all { second.getFloat(it * 4) == 0f })
            check((0 until 777).all { output.getFloat(it * 8) == output.getFloat(it * 8 + 4) })
            check((0 until 777).any { abs(output.getFloat(it * 8)) > 0.05f })
            check(!engine.render(ByteBuffer.allocate(8192), 777))
            check(!engine.render(output.asReadOnlyBuffer().order(ByteOrder.nativeOrder()), 1))
            check(!engine.render(output, 778) && !engine.render(output, -1) && !engine.render(output, 16385))
            output.position(1)
            check(!engine.render(output, 1))
            output.clear()
            val unaligned = ByteBuffer.allocateDirect(17).position(1).slice().order(ByteOrder.nativeOrder())
            check(!engine.render(unaligned, 1))
            check(engine.clear() && engine.add(-1) == null)
            val osc = engine.add(sine.code)!!
            val monitor = engine.add(stereo.code)!!
            check(engine.frequency(osc, 330.0))
            check(!engine.connect(osc, 256, monitor, 0))
            check(!engine.connect(osc, 0, osc, 0))
            check(engine.connect(osc, 0, monitor, 0))
            check(engine.render(output, 777))
            check((0 until 1554).all { output.getFloat(it * 4) == 0f })
            check(engine.monitor(0.1) && engine.render(output, 777))
            check((0 until 777).any { abs(output.getFloat(it * 8)) > 0.05f })
            check((0 until 777).all { output.getFloat(it * 8 + 4) == 0f })
            check(engine.disconnect(osc, 0, monitor, 0))
            check(!engine.disconnect(osc, 0, monitor, 0))
            check(engine.remove(osc) && !engine.remove(osc))
        }
    }
    val closed = RackEngine(48000)
    closed.close()
    closed.close()
    check(runCatching { closed.render(output, 1) }.isFailure)
    println("Kotlin JNI bridge verified: ${catalog.size} modules, independent handles, silent edits, and bounded direct stereo buffers")
}
