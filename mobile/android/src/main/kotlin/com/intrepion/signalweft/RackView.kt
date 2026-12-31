package com.intrepion.signalweft

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.MotionEvent
import android.view.View

/** Native, event-driven Canvas: no animation timer or allocations of GPU textures. */
class RackView(context: Context, initial: RackScene, private val changed: (RackScene) -> Unit) : View(context) {
    var scene: RackScene = initial
        set(value) { field = value; invalidate() }
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private var drag: Int? = null
    private var offset = Point(0f, 0f)

    init { importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        canvas.drawColor(Color.rgb(12, 18, 22))
        fun box(x: Float, y: Float, w: Float, h: Float, color: Int) {
            paint.color = color
            canvas.drawRect(x * width, y * height, (x+w)*width, (y+h)*height, paint)
        }
        val gold = Color.rgb(218, 189, 105)
        for (n in scene.nodes) {
            val p = n.point
            if (scene.selected == n.id) box(p.x - .006f, p.y - .006f, RackScene.WIDTH + .012f, RackScene.HEIGHT + .012f, Color.rgb(90, 218, 160))
            box(p.x, p.y, RackScene.WIDTH, RackScene.HEIGHT, Color.rgb(40, 58, 62))
            box(p.x, p.y, RackScene.WIDTH, .075f, Color.rgb(21, 35, 39))
            paint.color = Color.WHITE
            paint.textSize = resources.displayMetrics.scaledDensity * 11
            val left = (p.x + .012f) * width
            canvas.save()
            canvas.clipRect(left, p.y * height, (p.x + RackScene.WIDTH - .012f) * width, (p.y + .075f) * height)
            canvas.drawText(n.module.name, left, (p.y + .052f) * height, paint)
            canvas.restore()
            for (output in listOf(false, true)) {
                val count = if (output) n.module.outputs else n.module.inputs
                for (index in 0 until count) {
                    val port = scene.port(n.id, index, output) ?: continue
                    paint.color = gold
                    canvas.drawCircle(port.x * width, port.y * height, 4 * resources.displayMetrics.density, paint)
                }
            }
        }
        paint.color = gold
        paint.strokeWidth = 2 * resources.displayMetrics.density
        for (edge in scene.cables) {
            val from = scene.port(edge.from, edge.output, true) ?: continue
            val to = scene.port(edge.to, edge.input, false) ?: continue
            canvas.drawLine(from.x * width, from.y * height, to.x * width, to.y * height, paint)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (width == 0 || height == 0) return false
        val point = Point(event.x / width, event.y / height)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val node = scene.hit(point) ?: return false
                drag = node.id
                offset = Point(point.x - node.point.x, point.y - node.point.y)
                parent.requestDisallowInterceptTouchEvent(true)
                scene = scene.copy(selected = node.id)
                changed(scene)
            }
            MotionEvent.ACTION_MOVE -> {
                val id = drag ?: return false
                scene.move(id, Point(point.x-offset.x, point.y-offset.y))?.let {
                    scene = it; changed(it)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                drag = null
                parent.requestDisallowInterceptTouchEvent(false)
                if (event.actionMasked == MotionEvent.ACTION_UP) performClick()
            }
            else -> return false
        }
        return true
    }
    override fun performClick(): Boolean { super.performClick(); return true }
}
