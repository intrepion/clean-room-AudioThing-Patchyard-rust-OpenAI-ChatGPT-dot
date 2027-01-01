package com.intrepion.signalweft

import android.content.Context
import android.media.AudioFocusRequest
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.media.AudioRouting
import android.os.Handler
import android.os.Looper
import android.os.Process

/** API 26+, stereo PCM float output. No microphone permission or input route. */
class AndroidAudioSink(context: Context) : StereoSink {
    private val manager = requireNotNull(context.getSystemService(AudioManager::class.java))
    private val events = OutputEvents()
    override val interruption: OutputInterruption? get() = events.interruption
    private var hasFocus = false
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(attributes)
        .setAcceptsDelayedFocusGain(false)
        .setWillPauseWhenDucked(true)
        .setOnAudioFocusChangeListener({ change ->
            events.focusChanged(change == AudioManager.AUDIOFOCUS_GAIN)
        }, Handler(Looper.getMainLooper())).build()
    private val track: AudioTrack
    override val sampleRate: Int
        get() = track.sampleRate
    private val listener = AudioRouting.OnRoutingChangedListener { route ->
        events.routeChanged(route.routedDevice?.id)
    }

    init {
        val rate = AudioTrack.getNativeOutputSampleRate(AudioManager.STREAM_MUSIC)
        val minimum = AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_FLOAT)
        require(minimum > 0) { "Stereo float output unavailable" }
        track = AudioTrack.Builder()
            .setAudioAttributes(attributes)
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
        check(manager.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) { "Audio focus denied" }
        hasFocus = true
        track.play()
        check(track.playState == AudioTrack.PLAYSTATE_PLAYING)
        // A device may not be available before playback starts. Null is not
        // treated as a route loss until a real route has been observed.
        track.routedDevice?.id?.let(events::routeChanged)
    }

    override fun write(samples: FloatArray, offset: Int, length: Int): Int {
        if (events.interruption != null) return -1
        return track.write(samples, offset, length, AudioTrack.WRITE_NON_BLOCKING)
    }

    override fun close() {
        try {
            track.removeOnRoutingChangedListener(listener)
            if (track.playState == AudioTrack.PLAYSTATE_PLAYING) track.pause()
            track.flush()
        } finally {
            try { track.release() } finally { if (hasFocus) manager.abandonAudioFocusRequest(focus) }
        }
    }
}
