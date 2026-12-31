package com.intrepion.signalweft

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.media.AudioRouting
import android.os.Handler
import android.os.Looper
import android.os.Process
import java.util.concurrent.atomic.AtomicBoolean

/** API 26+, stereo PCM float output. No microphone permission or input route. */
class AndroidAudioSink : StereoSink {
    private val routeChanged = AtomicBoolean(false)
    private val track: AudioTrack
    override val sampleRate: Int
        get() = track.sampleRate
    private var lastRoute: Int? = null
    private val listener = AudioRouting.OnRoutingChangedListener { route ->
        val next = route.routedDevice?.id
        val previous = lastRoute
        if (previous != null && previous != next) routeChanged.set(true)
        lastRoute = next
    }

    init {
        val rate = AudioTrack.getNativeOutputSampleRate(AudioManager.STREAM_MUSIC)
        val minimum = AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_FLOAT)
        require(minimum > 0) { "Stereo float output unavailable" }
        track = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setAudioFormat(AudioFormat.Builder().setSampleRate(rate)
                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                .setEncoding(AudioFormat.ENCODING_PCM_FLOAT).build())
            .setTransferMode(AudioTrack.MODE_STREAM)
            .setBufferSizeInBytes(maxOf(minimum, 256 * 8 * 4))
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
        if (track.state != AudioTrack.STATE_INITIALIZED) {
            track.release()
            error("AudioTrack initialization failed")
        }
        try {
            track.addOnRoutingChangedListener(listener, Handler(Looper.getMainLooper()))
        } catch (failure: Exception) {
            track.release()
            throw failure
        }
    }

    override fun start() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
        track.play()
        check(track.playState == AudioTrack.PLAYSTATE_PLAYING)
    }

    override fun write(samples: FloatArray, offset: Int, length: Int): Int {
        if (routeChanged.get()) return -1
        return track.write(samples, offset, length, AudioTrack.WRITE_NON_BLOCKING)
    }

    override fun close() {
        try {
            track.removeOnRoutingChangedListener(listener)
            if (track.playState == AudioTrack.PLAYSTATE_PLAYING) track.pause()
            track.flush()
        } finally {
            track.release()
        }
    }
}
