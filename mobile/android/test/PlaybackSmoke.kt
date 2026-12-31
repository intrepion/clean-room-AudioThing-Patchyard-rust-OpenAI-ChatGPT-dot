package com.intrepion.signalweft

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.abs

private fun await(latch: CountDownLatch) = check(latch.await(5, TimeUnit.SECONDS)) { "Output test timed out" }
private fun eventually(predicate: () -> Boolean) {
    val deadline = System.nanoTime() + 5_000_000_000
    while (!predicate()) {
        check(System.nanoTime() < deadline) { "Output state timed out" }
        Thread.sleep(1)
    }
}

private class FakeSink(private val fail: Boolean = false) : StereoSink {
    override val sampleRate = 44100
    val started = CountDownLatch(1)
    val muted = CountDownLatch(1)
    val signal = CountDownLatch(1)
    val closed = CountDownLatch(1)
    private var writes = 0
    private var owner: Thread? = null
    override fun start() { owner = Thread.currentThread(); started.countDown() }
    override fun write(samples: FloatArray, offset: Int, length: Int): Int {
        check(owner == Thread.currentThread())
        check(length > 0 && offset % 2 == 0 && length % 2 == 0)
        if (fail) return -6
        check(samples.all { it.isFinite() && abs(it) <= 0.2f })
        if (samples.all { it == 0f }) muted.countDown()
        if (samples.any { abs(it) > 0.05f }) signal.countDown()
        // Exercise both short writes and full-buffer backpressure.
        writes++
        return if (writes % 3 == 0) 0 else minOf(80, length)
    }
    override fun close() { closed.countDown() }
}

fun main() {
    val creates = AtomicInteger()
    val first = FakeSink()
    val controller = PlaybackController { creates.incrementAndGet(); first }
    check(creates.get() == 0 && !controller.monitor(0.1f))
    check(controller.start { it.sampleRate == 44100 })
    check(!controller.start { true })
    await(first.started)
    await(first.muted)
    check(controller.monitor(0.1f) && !controller.monitor(0.3f) && !controller.monitor(Float.NaN))
    await(first.signal)
    controller.stop()
    await(first.closed)
    check(controller.state == PlaybackState.STOPPED && !controller.monitor(0.1f))
    controller.close()
    val failed = FakeSink(true)
    PlaybackController { failed }.use { playback ->
        check(playback.start { true })
        await(failed.closed)
        eventually { playback.state == PlaybackState.FAILED }
        check(playback.error != null && !playback.start { true })
    }
    val rejected = FakeSink()
    PlaybackController { rejected }.use { playback ->
        check(playback.start { false })
        await(rejected.closed)
        eventually { playback.state == PlaybackState.FAILED }
        check(rejected.started.count == 1L)
    }
    PlaybackController { error("No device") }.use { playback ->
        check(playback.start { true })
        eventually { playback.state == PlaybackState.FAILED }
        check(playback.error == "No device")
    }
    println("Kotlin playback verified: explicit start, actual sink rate, silence, short writes, backpressure, stop/join, and fail-closed output")
}
