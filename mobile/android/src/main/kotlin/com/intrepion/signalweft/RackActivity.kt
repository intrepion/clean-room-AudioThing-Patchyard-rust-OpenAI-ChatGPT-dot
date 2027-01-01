package com.intrepion.signalweft

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView

/** Native Android controls are also the non-gesture editing path. */
class RackActivity : Activity() {
    private lateinit var scene: RackScene
    private lateinit var rack: RackView
    private lateinit var selectedLabel: TextView
    private lateinit var status: TextView
    private lateinit var toggle: Button
    private lateinit var controls: LinearLayout
    private lateinit var level: SeekBar
    private val catalog by lazy { RackEngine.catalog() }
    private val player = PlaybackController { AndroidAudioSink(applicationContext) }
    private val handler = Handler(Looper.getMainLooper())
    private var pending: Pair<Int, Int>? = null
    private var bufferingRate=48000
    private var bufferingButton:Button?=null
    private val poll = object : Runnable {
        override fun run() {
            refreshPlayback()
            if (player.state == PlaybackState.PLAYING || player.state == PlaybackState.STARTING) handler.postDelayed(this, 250)
        }
    }
    private fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()
    private fun button(label: String, action: () -> Unit) = Button(this).apply {
        text = label; setOnClickListener { action() }
    }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        scene = RackScene.starter(catalog)
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12),dp(12),dp(12),dp(12)) }
        column.addView(TextView(this).apply { text = "SIGNALWEFT · Native modular rack"; textSize = 22f })
        rack = RackView(this, scene) { next ->
            val selectionChanged = scene.selected != next.selected
            scene = next
            if (selectionChanged) refreshSelection()
        }
        column.addView(rack, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(320)))
        column.addView(button("Add module") { choose("Module catalog", catalog.map { it.name }) { edit(scene.add(catalog[it])) } })
        column.addView(button("Select module") {
            val nodes = scene.nodes
            choose("Select module", nodes.map { "${it.module.name} · ${it.id}" }) { select(nodes[it].id) }
        })
        selectedLabel = TextView(this)
        column.addView(selectedLabel)
        controls = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(controls)
        status = TextView(this).apply { accessibilityLiveRegion = android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE }
        column.addView(status)
        column.addView(button("Review local patch JSON") {
            stopPlayback()
            val intent=Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE);type="application/json"
                putExtra(Intent.EXTRA_LOCAL_ONLY,true)
            }
            try{startActivityForResult(intent,477)}catch(_:android.content.ActivityNotFoundException){status.text="No local document picker available."}
        })

        toggle = button("Enable audio") { togglePlayback() }
        column.addView(toggle)
        level = SeekBar(this).apply {
            max = 20; progress = 5; contentDescription = "Monitor level"
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(bar: SeekBar, progress: Int, fromUser: Boolean) {
                    if (fromUser) player.monitor(progress / 100f)
                }
                override fun onStartTrackingTouch(bar: SeekBar) {}
                override fun onStopTrackingTouch(bar: SeekBar) {}
            })
        }
        column.addView(level)
        column.addView(TextView(this).apply { text = "Audio is off until enabled. Structural edits stop output. No microphone access." })
        setContentView(ScrollView(this).apply { addView(column) })
        refreshSelection()
        refreshPlayback()
    }

    private fun choose(title: String, items: List<String>, picked: (Int) -> Unit) {
        if (items.isEmpty()) { status.text = "No matching options"; return }
        AlertDialog.Builder(this).setTitle(title).setItems(items.toTypedArray()) { _, index -> picked(index) }.show()
    }
    private fun select(id: Int) { scene = scene.copy(selected = id); rack.scene = scene; refreshSelection() }
    private fun edit(candidate: RackScene?) {
        if (candidate == null) { status.text = "Edit rejected; patch unchanged."; return }
        stopPlayback()
        scene = candidate
        rack.scene = scene
        pending = null
        refreshSelection()
        status.text = "Patch updated. Audio is off."
    }
    private fun refreshSelection() {
        controls.removeAllViews()
        bufferingButton=null
        val node = scene.selected?.let { scene.node(it) }
        selectedLabel.text = node?.let { "${it.module.name} · ${it.id}" } ?: "Select a module"
        if (node == null) return
        val buffering=TextView(this).apply {text="Select a reference rate and inspect declared buffering.";accessibilityLiveRegion=android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE}
        val rateButton=button("Buffering reference: $bufferingRate Hz") {
            val rates=listOf(44100,48000,96000)
            choose("Buffering reference rate",rates.map { "$it Hz" }) { index ->
                bufferingRate=rates[index];refreshSelection()
            }
        }
        controls.addView(rateButton)
        bufferingButton=button("Inspect declared buffering") {
            if(player.state==PlaybackState.PLAYING||player.state==PlaybackState.STARTING)return@button
            buffering.text="Module ${node.id}: "+scene.inspectBuffering(node.id,bufferingRate).description(bufferingRate)
        }.apply {isEnabled=player.state!=PlaybackState.PLAYING&&player.state!=PlaybackState.STARTING}
        controls.addView(bufferingButton)
        controls.addView(buffering)
        if (node.module.outputs > 0) controls.addView(button("Choose output") {
            choose("Output socket", (1..node.module.outputs).map { "Output $it" }) {
                pending = node.id to it; status.text = "Choose the destination module and input."
            }
        })
        if (node.module.inputs > 0) controls.addView(button("Connect input") {
            val source = pending
            if (source == null) { status.text = "Choose an output first."; return@button }
            choose("Input socket", (1..node.module.inputs).map { "Input $it" }) {
                edit(scene.connect(SceneCable(source.first, source.second, node.id, it)))
            }
        })
        controls.addView(button("Disconnect incoming cable") {
            val incoming = scene.cables.filter { it.to == node.id }
            choose("Disconnect", incoming.map { "${scene.node(it.from)?.module?.name} output ${it.output+1} → input ${it.input+1}" }) {
                edit(scene.disconnect(incoming[it]))
            }
        })
        val movement = LinearLayout(this)
        for ((label, delta) in listOf("Left" to Point(-.03f,0f), "Right" to Point(.03f,0f), "Up" to Point(0f,-.03f), "Down" to Point(0f,.03f))) {
            movement.addView(button(label) {
                val current = scene.node(node.id) ?: return@button
                scene.move(node.id, Point(current.point.x+delta.x,current.point.y+delta.y))?.let {
                    scene = it; rack.scene = it
                }
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        controls.addView(movement)
        controls.addView(button("Remove module") { edit(scene.remove(node.id)) })
    }

    private fun refreshPlayback() {
        val active = player.state == PlaybackState.PLAYING || player.state == PlaybackState.STARTING
        toggle.text = if (active) "Stop audio" else "Enable audio"
        bufferingButton?.isEnabled=!active
        status.text = when (player.state) {
            PlaybackState.PLAYING -> "Monitoring"
            PlaybackState.STARTING -> "Starting audio"
            PlaybackState.STOPPED -> "Audio off"
            PlaybackState.INTERRUPTED -> "${player.error}. Tap Enable audio to reconnect."
            PlaybackState.FAILED -> "Audio unavailable: ${player.error}"
        }
    }
    private fun togglePlayback() {
        if (player.state == PlaybackState.PLAYING || player.state == PlaybackState.STARTING) {
            stopPlayback(); return
        }
        player.stop()
        val snapshot = scene
        if (player.start { snapshot.configure(it) }) player.monitor(level.progress / 100f)
        handler.removeCallbacks(poll)
        handler.post(poll)
    }
    private fun stopPlayback() {
        handler.removeCallbacks(poll)
        player.stop()
        if (::toggle.isInitialized) refreshPlayback()
    }
    @Deprecated("Native Android document picker result")
    override fun onActivityResult(requestCode:Int,resultCode:Int,data:Intent?) {
        super.onActivityResult(requestCode,resultCode,data)
        if(requestCode!=477||resultCode!=RESULT_OK)return
        val uri=data?.data?:return
        if(uri.scheme!="content")return
        stopPlayback()
        status.text="Reviewing selected local patch..."
        val descriptions=catalog
        Thread {
            val result=try{
                contentResolver.openInputStream(uri)?.use{stream->
                    RackEngine.reviewStream(stream)?.use{review->
                        val nodes=review.nodes
                        val edges=review.cables
                        Triple("${nodes.size} modules, ${edges.size} cables",nodes.map{review.previewLabel(it,descriptions)},
                            nodes.map{review.detailsFor(it,edges,descriptions).joinToString("\n")})
                    }
                }
            }catch(_:Exception){null}
            runOnUiThread {
                if(isFinishing||isDestroyed)return@runOnUiThread
                if(result==null){status.text="Unable to review selected patch. Active rack unchanged.";return@runOnUiThread}
                status.text="Local patch reviewed. Active rack unchanged."
                choose(result.first,result.second){index->
                    AlertDialog.Builder(this).setTitle("Read-only module preview").setMessage(result.third[index])
                        .setPositiveButton("Close",null).show()
                }
            }
        }.start()
    }
    override fun onPause() { stopPlayback(); super.onPause() }
    override fun onDestroy() { stopPlayback(); super.onDestroy() }
}
