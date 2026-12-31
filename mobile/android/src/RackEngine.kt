package com.intrepion.signalweft

import java.nio.ByteBuffer
import java.nio.ByteOrder

data class RackModule(val code: Int, val name: String, val inputs: Int, val outputs: Int)

/**
 * Owns one native DSP engine. The owner must stop and join the single render
 * caller before graph edits or close. Only monitor may overlap rendering.
 * No device is opened by this bridge.
 */
class RackEngine(val sampleRate: Int) : AutoCloseable {
    companion object {
        init { System.loadLibrary("signalweft_jni") }
        const val MAX_FRAMES = 16384
        private external fun nativeCount(): Int
        private external fun nativeName(code: Int): String
        private external fun nativeInputs(code: Int): Int
        private external fun nativeOutputs(code: Int): Int
        fun catalog(): List<RackModule> = (0 until nativeCount()).map {
            RackModule(it, nativeName(it), nativeInputs(it), nativeOutputs(it))
        }
        fun buffer(frames: Int): ByteBuffer {
            require(frames in 1..MAX_FRAMES)
            return ByteBuffer.allocateDirect(frames * 8).order(ByteOrder.nativeOrder())
        }
    }

    private var handle: Long = nativeCreate(sampleRate)
    init { require(handle != 0L) { "Unsupported sample rate" } }
    private fun live(): Long {
        check(handle != 0L) { "Engine closed" }
        return handle
    }
    override fun close() {
        if (handle != 0L) {
            nativeDestroy(handle)
            handle = 0L
        }
    }
    fun clear(): Boolean = nativeClear(live())
    fun add(code: Int): Int? = nativeAdd(live(), code).takeIf { it > 0 }
    fun remove(id: Int): Boolean = nativeRemove(live(), id)
    fun connect(from: Int, out: Int, to: Int, input: Int, gain: Double = 1.0): Boolean =
        nativeConnect(live(), from, out, to, input, gain)
    fun disconnect(from: Int, out: Int, to: Int, input: Int): Boolean =
        nativeDisconnect(live(), from, out, to, input)
    fun frequency(id: Int, hz: Double): Boolean = nativeFrequency(live(), id, hz)
    fun monitor(gain: Double): Boolean = nativeMonitor(live(), gain)

    /** Writes from offset zero; never changes buffer position or limit. */
    fun render(output: ByteBuffer, frames: Int): Boolean {
        val engine = live()
        if (frames !in 0..MAX_FRAMES || !output.isDirect || output.isReadOnly ||
            output.order() != ByteOrder.nativeOrder() || output.position() != 0 ||
            output.limit() < frames * 8) return false
        return nativeRender(engine, output, frames)
    }

    private external fun nativeCreate(rate: Int): Long
    private external fun nativeDestroy(engine: Long)
    private external fun nativeClear(engine: Long): Boolean
    private external fun nativeAdd(engine: Long, code: Int): Int
    private external fun nativeRemove(engine: Long, id: Int): Boolean
    private external fun nativeConnect(engine: Long, from: Int, out: Int, to: Int, input: Int, gain: Double): Boolean
    private external fun nativeDisconnect(engine: Long, from: Int, out: Int, to: Int, input: Int): Boolean
    private external fun nativeFrequency(engine: Long, id: Int, hz: Double): Boolean
    private external fun nativeMonitor(engine: Long, gain: Double): Boolean
    private external fun nativeRender(engine: Long, output: ByteBuffer, frames: Int): Boolean
}
