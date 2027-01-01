package com.intrepion.signalweft

import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/** Only the output worker calls this sink; write must return promptly. */
interface StereoSink : AutoCloseable {
    val sampleRate: Int
    val interruption: OutputInterruption? get() = null
    fun start()
    /** Return an even number of floats written, zero if full, or a negative error. */
    fun write(samples: FloatArray, offset: Int, length: Int): Int
}

enum class OutputInterruption(val detail: String) {
    FOCUS_LOST("Audio focus lost"),
    ROUTE_CHANGED("Audio output route changed"),
    FORMAT_CHANGED("Audio output format changed")
}

/** Each sink owns a fresh one-way latch; late notifications cannot affect new sessions. */
class OutputEvents {
    private val first = AtomicReference<OutputInterruption?>(null)
    private val route = AtomicReference<Int?>(null)
    val interruption: OutputInterruption? get() = first.get()
    fun focusChanged(gained: Boolean) { if (!gained) first.compareAndSet(null, OutputInterruption.FOCUS_LOST) }
    fun routeChanged(next: Int?) {
        val previous = route.getAndSet(next)
        if (previous != null && previous != next) first.compareAndSet(null, OutputInterruption.ROUTE_CHANGED)
    }
}

enum class PlaybackState { STOPPED, STARTING, PLAYING, INTERRUPTED, FAILED }
private class InterruptedOutput(val event: OutputInterruption) : Exception(event.detail)

/**
 * Owner (UI thread) invokes start/stop/close. The worker exclusively owns the
 * sink and native graph. The monitor mailbox is the only live control.
 * No device opens until an explicit start. A failure never restarts playback.
 */
class PlaybackController(private val openSink: () -> StereoSink) : AutoCloseable {
    private val running = AtomicBoolean(false)
    private val gain = AtomicInteger(0)
    private var worker: Thread? = null
    @Volatile var state = PlaybackState.STOPPED
        private set
    @Volatile var error: String? = null
        private set

    fun start(configure: (RackEngine) -> Boolean): Boolean {
        if (worker != null) return false
        gain.set(0)
        error = null
        state = PlaybackState.STARTING
        running.set(true)
        val thread = Thread({ runOutput(configure) }, "signalweft-output")
        worker = thread
        thread.start()
        return true
    }

    fun monitor(value: Float): Boolean {
        if (!running.get() || !value.isFinite() || value !in 0f..0.2f) return false
        gain.set(value.toRawBits())
        return true
    }

    private fun checkSession(sink: StereoSink, rate: Int) {
        sink.interruption?.let { throw InterruptedOutput(it) }
        if (sink.sampleRate != rate) throw InterruptedOutput(OutputInterruption.FORMAT_CHANGED)
    }

    private fun runOutput(configure: (RackEngine) -> Boolean) {
        try {
            openSink().use { sink ->
                val rate=sink.sampleRate
                checkSession(sink,rate)
                RackEngine(rate).use { engine ->
                    check(configure(engine)) { "Rack configuration rejected" }
                    val frames = 256
                    val bytes = RackEngine.buffer(frames)
                    val view = bytes.asFloatBuffer()
                    val samples = FloatArray(frames * 2)
                    if (!running.get()) return
                    sink.start()
                    checkSession(sink,rate)
                    if (!running.get()) return
                    state = PlaybackState.PLAYING
                    while (running.get()) {
                        checkSession(sink,rate)
                        check(engine.monitor(Float.fromBits(gain.get()).toDouble().coerceAtMost(0.2)))
                        check(engine.render(bytes, frames)) { "Render failed" }
                        view.position(0)
                        view.get(samples)
                        var offset = 0
                        while (running.get() && offset < samples.size) {
                            checkSession(sink,rate)
                            val written = sink.write(samples, offset, samples.size - offset)
                            checkSession(sink,rate)
                            check(written in 0..(samples.size - offset) && written % 2 == 0) {
                                "Output write failed"
                            }
                            if (written == 0) Thread.sleep(1)
                            offset += written
                        }
                    }
                }
            }
        } catch (interrupted: InterruptedOutput) {
            if (running.get()) {
                error = interrupted.event.detail
                state = PlaybackState.INTERRUPTED
            }
        } catch (failure: Exception) {
            if (running.get()) {
                error = failure.message ?: "Output failed"
                state = PlaybackState.FAILED
            }
        } finally {
            running.set(false)
            gain.set(0)
            if (state != PlaybackState.FAILED && state != PlaybackState.INTERRUPTED) state = PlaybackState.STOPPED
        }
    }

    fun stop() {
        running.set(false)
        gain.set(0)
        worker?.join()
        worker = null
        state = PlaybackState.STOPPED
    }

    override fun close() = stop()
}
