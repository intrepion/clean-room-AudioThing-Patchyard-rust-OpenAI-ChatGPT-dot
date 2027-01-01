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
    val limiter=catalog.single { it.name=="Lookahead limiter" }
    check(RackEngine.moduleDeclaredLatency(limiter.code,44100)==221)
    check(RackEngine.moduleDeclaredLatency(limiter.code,96000)==480)
    check(RackEngine.moduleDeclaredLatency(-1,48000)==null)
    RackEngine(48000).use { e ->
        check(e.declaredBuffering(2)==DeclaredBuffering.Known(0,0))
        check(e.declaredBuffering(0)==DeclaredBuffering.Unavailable)
        val band=e.add(catalog.single { it.name=="Stereo spectral band" }.code)!!
        check(e.declaredBuffering(band)==DeclaredBuffering.Disconnected)
        check(e.connect(1,0,band,0) && e.connect(band,0,2,0))
        check(e.declaredBuffering(2)==DeclaredBuffering.Known(0,1024))
        val delay=e.add(catalog.single { it.name=="Fractional delay" }.code)!!
        check(e.connect(1,0,delay,0) && e.connect(delay,0,2,1))
        check(e.declaredBuffering(2)==DeclaredBuffering.Unknown)
    }
    RackEngine(48000).use{engine->
        check(engine.frequency(1,330.0));val original=engine.exportPortable()!!
        val folder=java.nio.file.Files.createTempDirectory("signalweft-numeric-review").toFile()
        try{
            val file=java.io.File(folder,"numeric.json");file.writeBytes(original)
            RackEngine.reviewLocalFile(file)!!.use{review->
                check(review.nodes.size==2&&review.cables.size==2&&review.nodes.first().frequency==330.0)
                val details=review.nodeDetails(1,catalog)
                check(details.any{it=="Frequency 330.0 Hz"})
                check(details.any{it.contains("#1:")&&it.contains("→ #2:")})
                check(review.nodeDetails(999,catalog).isEmpty())
                check(engine.exportPortable()!!.contentEquals(original))
                check(engine.importPortable(review)&&engine.runtimeID(1)!=null)
                check(engine.exportPortable()!!.contentEquals(original))
                check(engine.add(0)==null)
            }
            check(RackEngine.reviewPortable("invalid".toByteArray())==null)
            check(RackEngine.reviewStream(java.io.ByteArrayInputStream(ByteArray(RackEngine.MAX_PATCH_BYTES+1)))==null)
            RackEngine.reviewStream(java.io.ByteArrayInputStream(original))!!.use{check(it.nodes.size==2)}

            check(engine.clear())
        }finally{folder.deleteRecursively()}
    }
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
