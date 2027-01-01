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

private class FakeSink(private val fail: Boolean = false, initialRate:Int=44100) : StereoSink {
    val events=OutputEvents()
    override val interruption get()=events.interruption
    @Volatile override var sampleRate=initialRate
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
        if (fail || interruption != null) return -6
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
    val events=OutputEvents()
    events.routeChanged(null);events.routeChanged(21);events.routeChanged(21)
    check(events.interruption==null)
    events.routeChanged(null);check(events.interruption==OutputInterruption.ROUTE_CHANGED)
    events.focusChanged(false);events.focusChanged(true)
    check(events.interruption==OutputInterruption.ROUTE_CHANGED)
    val focusEvents=OutputEvents();focusEvents.focusChanged(true);check(focusEvents.interruption==null)
    focusEvents.focusChanged(false);focusEvents.focusChanged(true);check(focusEvents.interruption==OutputInterruption.FOCUS_LOST)
    val a=FakeSink();val b=FakeSink(initialRate=96000);val sessions=AtomicInteger()
    PlaybackController { if(sessions.getAndIncrement()==0)a else b }.use { playback ->
        check(playback.start { it.sampleRate==44100 });await(a.started);await(a.muted)
        a.events.focusChanged(false);a.events.focusChanged(true)
        await(a.closed);eventually{playback.state==PlaybackState.INTERRUPTED}
        check(playback.error==OutputInterruption.FOCUS_LOST.detail && sessions.get()==1)
        check(!playback.start{true});playback.stop()
        check(playback.start{it.sampleRate==96000});await(b.started);await(b.muted)
        a.events.routeChanged(1);a.events.routeChanged(2)
        check(playback.state==PlaybackState.PLAYING && sessions.get()==2)
        b.sampleRate=48000
        await(b.closed);eventually{playback.state==PlaybackState.INTERRUPTED}
        check(playback.error==OutputInterruption.FORMAT_CHANGED.detail)
    }
    val rerouted=FakeSink()
    PlaybackController { rerouted }.use { playback ->
        check(playback.start { true });await(rerouted.started)
        rerouted.events.routeChanged(1);rerouted.events.routeChanged(2)
        await(rerouted.closed);eventually{playback.state==PlaybackState.INTERRUPTED}
        check(playback.error==OutputInterruption.ROUTE_CHANGED.detail)
    }
    println("Kotlin playback verified: explicit start, actual sink rate, silence, short writes, backpressure, stop/join, focus, route, and format interruptions, and no automatic restart")
}
