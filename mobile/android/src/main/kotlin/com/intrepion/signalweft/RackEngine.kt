package com.intrepion.signalweft

import java.io.File
import java.io.ByteArrayOutputStream
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.ByteBuffer
import java.nio.ByteOrder

data class RackModule(val code: Int, val name: String, val inputs: Int, val outputs: Int)

sealed class DeclaredBuffering {
    data class Known(val earliest: Int, val latest: Int) : DeclaredBuffering()
    object Unknown : DeclaredBuffering()
    object Disconnected : DeclaredBuffering()
    object Unavailable : DeclaredBuffering()
    fun description(rate: Int): String = when(this) {
        is Known -> "Declared $earliest–$latest frames at $rate Hz"
        Unknown -> "Declared buffering unknown"
        Disconnected -> "No connected audio path"
        Unavailable -> "Buffering unavailable"
    }
    companion object {
        fun decode(packed: Long): DeclaredBuffering = when {
            packed == -1L -> Unknown
            packed == -2L -> Disconnected
            packed < 0 -> Unavailable
            else -> Known((packed ushr 32).toInt(), (packed and 0xffffffffL).toInt())
        }
    }
}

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
        const val MAX_PATCH_BYTES=512*1024
        private external fun nativeReviewCreate(data:ByteArray):Long
        private external fun nativeReviewDestroy(review:Long)
        private external fun nativeReviewInfo(review:Long,field:Int):Int
        private external fun nativeReviewNode(review:Long,index:Int,field:Int):Int
        private external fun nativeReviewControlID(review:Long,node:Int,index:Int):Int
        private external fun nativeReviewControlValue(review:Long,node:Int,index:Int):Double
        private external fun nativeReviewFrequency(review:Long,node:Int):Double
        private external fun nativeReviewCable(review:Long,index:Int,field:Int):Int
        private external fun nativeReviewGain(review:Long,index:Int):Double
        fun reviewPortable(data:ByteArray):PortableReview?{
            if(data.isEmpty()||data.size>MAX_PATCH_BYTES)return null
            return nativeReviewCreate(data).takeIf{it!=0L}?.let{PortableReview(it)}
        }
        fun reviewLocalFile(file:File):PortableReview?{
            val path=file.toPath()
            if(!Files.isRegularFile(path,LinkOption.NOFOLLOW_LINKS)||Files.size(path)>MAX_PATCH_BYTES)return null
            return file.inputStream().use{reviewStream(it)}
        }
        /** Caller-selected stream only; never read past the portable size ceiling. */
        fun reviewStream(stream:java.io.InputStream):PortableReview?{
            val data=ByteArrayOutputStream()
            run{
                val block=ByteArray(65536)
                while(true){
                    val n=stream.read(block,0,minOf(block.size,MAX_PATCH_BYTES+1-data.size()))
                    if(n<0)break
                    if(n==0)return null
                    data.write(block,0,n);if(data.size()>MAX_PATCH_BYTES)return null
                }
            }
            return reviewPortable(data.toByteArray())
        }
        private external fun nativeModuleDeclaredLatency(code: Int, rate: Int): Int
        fun moduleDeclaredLatency(code: Int, rate: Int): Int? = nativeModuleDeclaredLatency(code,rate).takeIf { it >= 0 }
        fun catalog(): List<RackModule> = (0 until nativeCount()).map {
            RackModule(it, nativeName(it), nativeInputs(it), nativeOutputs(it))
        }
        fun buffer(frames: Int): ByteBuffer {
            require(frames in 1..MAX_FRAMES)
            return ByteBuffer.allocateDirect(frames * 8).order(ByteOrder.nativeOrder())
        }
    }

    data class PortableControl(val id:Int,val value:Double)
    data class PortableNode(val id:Int,val code:Int,val x:Int,val y:Int,val frequency:Double?,val controls:List<PortableControl>)
    data class PortableCable(val from:Int,val output:Int,val to:Int,val input:Int,val gain:Double)
    class PortableReview internal constructor(private var pointer:Long):AutoCloseable{
        internal fun live():Long{check(pointer!=0L){ "Review closed" };return pointer}
        val featureCount:Int get()=nativeReviewInfo(live(),2)
        val nodes:List<PortableNode> get()=(0 until nativeReviewInfo(live(),0)).map{n->
            val controls=(0 until nativeReviewNode(live(),n,4)).map{c->PortableControl(nativeReviewControlID(live(),n,c),nativeReviewControlValue(live(),n,c))}
            PortableNode(nativeReviewNode(live(),n,0),nativeReviewNode(live(),n,1),nativeReviewNode(live(),n,2),nativeReviewNode(live(),n,3),nativeReviewFrequency(live(),n).takeIf{it.isFinite()},controls)
        }
        val cables:List<PortableCable> get()=(0 until nativeReviewInfo(live(),1)).map{c->PortableCable(nativeReviewCable(live(),c,0),nativeReviewCable(live(),c,1),nativeReviewCable(live(),c,2),nativeReviewCable(live(),c,3),nativeReviewGain(live(),c))}
        fun previewLabel(node:PortableNode,catalog:List<RackModule>):String =
            "${catalog.firstOrNull{it.code==node.code}?.name ?: "Module code ${node.code}"} #${node.id}"
        fun nodeDetails(id:Int,catalog:List<RackModule>):List<String>{
            val node=nodes.firstOrNull{it.id==id}?:return emptyList()
            return detailsFor(node,cables,catalog)
        }
        internal fun detailsFor(node:PortableNode,edges:List<PortableCable>,catalog:List<RackModule>):List<String>{
            val id=node.id
            return listOf(previewLabel(node,catalog),"Anchor ${node.x}, ${node.y}")+
                listOfNotNull(node.frequency?.let{"Frequency $it Hz"})+
                node.controls.map{"Control ${it.id}: ${it.value}"}+
                edges.filter{it.from==id||it.to==id}.map{"#${it.from}:${it.output} → #${it.to}:${it.input}, gain ${it.gain}"}
        }
        override fun close(){if(pointer!=0L){nativeReviewDestroy(pointer);pointer=0L}}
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
    /** Explicit stopped-only import/export; caller holds both live handles. */
    fun importPortable(review:PortableReview):Boolean=nativeImportPortable(live(),review.live())
    fun runtimeID(authored:Int):Int?=nativeRuntimeId(live(),authored).takeIf{it>0}
    fun exportPortable():ByteArray?=nativeExportPortable(live())
    fun clear(): Boolean = nativeClear(live())
    fun add(code: Int): Int? = nativeAdd(live(), code).takeIf { it > 0 }
    fun remove(id: Int): Boolean = nativeRemove(live(), id)
    fun connect(from: Int, out: Int, to: Int, input: Int, gain: Double = 1.0): Boolean =
        nativeConnect(live(), from, out, to, input, gain)
    fun disconnect(from: Int, out: Int, to: Int, input: Int): Boolean =
        nativeDisconnect(live(), from, out, to, input)
    fun frequency(id: Int, hz: Double): Boolean = nativeFrequency(live(), id, hz)
    /** Query only after the owner has stopped and joined rendering. */
    fun declaredBuffering(id: Int): DeclaredBuffering = DeclaredBuffering.decode(nativeDeclaredBuffering(live(),id))
    fun monitor(gain: Double): Boolean = nativeMonitor(live(), gain)

    /** Writes from offset zero; never changes buffer position or limit. */
    fun render(output: ByteBuffer, frames: Int): Boolean {
        val engine = live()
        if (frames !in 0..MAX_FRAMES || !output.isDirect || output.isReadOnly ||
            output.order() != ByteOrder.nativeOrder() || output.position() != 0 ||
            output.limit() < frames * 8) return false
        return nativeRender(engine, output, frames)
    }

    private external fun nativeImportPortable(engine:Long,review:Long):Boolean
    private external fun nativeRuntimeId(engine:Long,authored:Int):Int
    private external fun nativeExportPortable(engine:Long):ByteArray?
    private external fun nativeCreate(rate: Int): Long
    private external fun nativeDestroy(engine: Long)
    private external fun nativeClear(engine: Long): Boolean
    private external fun nativeAdd(engine: Long, code: Int): Int
    private external fun nativeRemove(engine: Long, id: Int): Boolean
    private external fun nativeConnect(engine: Long, from: Int, out: Int, to: Int, input: Int, gain: Double): Boolean
    private external fun nativeDisconnect(engine: Long, from: Int, out: Int, to: Int, input: Int): Boolean
    private external fun nativeFrequency(engine: Long, id: Int, hz: Double): Boolean
    private external fun nativeDeclaredBuffering(engine: Long, id: Int): Long
    private external fun nativeMonitor(engine: Long, gain: Double): Boolean
    private external fun nativeRender(engine: Long, output: ByteBuffer, frames: Int): Boolean
}
