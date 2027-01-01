#if os(iOS) && canImport(AVFoundation)
import AVFoundation
import AudioToolbox
import Darwin

/// Sendability is narrowly scoped: the source-node closure is the sole render caller.
/// The controller only updates the atomic monitor while this lease is active.
private final class RenderLease: @unchecked Sendable {
    let engine: RackEngine
    init(_ engine: RackEngine) { self.engine = engine }
}

@MainActor public final class IOSAudioDriver: OutputDriver {
    private var audio: AVAudioEngine?
    private var active=false
    private var generation: UInt64=0
    private var source: AVAudioSourceNode?
    private var observers: [NSObjectProtocol] = []
    public var onEvent: (@MainActor @Sendable (PlaybackEvent) -> Void)?
    public init() {}
    public func activate() throws -> UInt32 {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback, mode: .default, options: [])
        try session.setActive(true)
        active=true
        generation &+= 1
        audio=AVAudioEngine()
        let rate = session.sampleRate
        guard rate.isFinite, rate >= 8000, rate <= 384000 else { throw PlaybackError.unsupportedRate }
        return UInt32(rate.rounded())
    }
    public func start(_ engine: RackEngine) throws {
        guard let audio, let format = AVAudioFormat(commonFormat: .pcmFormatFloat32,
                                         sampleRate: Double(engine.sampleRate),
                                         channels: 2, interleaved: false) else {
            throw PlaybackError.invalidBuffer
        }
        let lease = RenderLease(engine)
        let node = AVAudioSourceNode(format: format) { silence, _, frameCount, list in
            let buffers = UnsafeMutableAudioBufferListPointer(list)
            let frames = Int(frameCount)
            if buffers.count == 2, frames <= 16384,
               Int(buffers[0].mDataByteSize) >= frames * MemoryLayout<Float>.stride,
               Int(buffers[1].mDataByteSize) >= frames * MemoryLayout<Float>.stride,
               let left = buffers[0].mData?.assumingMemoryBound(to: Float.self),
               let right = buffers[1].mData?.assumingMemoryBound(to: Float.self),
               lease.engine.render(left: left, right: right, frames: frames) {
                silence.pointee = ObjCBool(false)
                return noErr
            }
            for buffer in buffers {
                if let bytes = buffer.mData { memset(bytes, 0, Int(buffer.mDataByteSize)) }
            }
            silence.pointee = ObjCBool(true)
            return noErr
        }
        audio.attach(node)
        source = node
        audio.connect(node, to: audio.mainMixerNode, format: format)
        // Bind observers before starting the render engine. The observer generation
        // must still match when the main actor processes an asynchronous event.
        let ticket=generation
        let center=NotificationCenter.default
        observers.append(center.addObserver(forName: AVAudioSession.interruptionNotification, object:nil, queue:.main){[weak self] note in
            let kind=(note.userInfo?[AVAudioSessionInterruptionTypeKey] as? NSNumber)?.uintValue
            let event:PlaybackEvent = kind == AVAudioSession.InterruptionType.ended.rawValue ? .interruptionEnded : .interruptionBegan
            Task { @MainActor in self?.deliver(event,ticket:ticket) }
        })
        for (name,event) in [(AVAudioSession.routeChangeNotification,PlaybackEvent.routeChanged),
                             (AVAudioSession.mediaServicesWereResetNotification,PlaybackEvent.mediaServicesReset)] {
            observers.append(center.addObserver(forName:name,object:nil,queue:.main){[weak self] _ in
                Task { @MainActor in self?.deliver(event,ticket:ticket) }
            })
        }
        observers.append(center.addObserver(forName:.AVAudioEngineConfigurationChange,object:audio,queue:.main){[weak self] _ in
            Task { @MainActor in self?.deliver(.engineConfigurationChanged,ticket:ticket) }
        })
        audio.prepare()
        try audio.start()
    }
    private func deliver(_ event:PlaybackEvent,ticket:UInt64) {
        guard active,generation==ticket else{return}
        onEvent?(event)
    }
    public func stop() {
        generation &+= 1
        let wasActive=active
        active=false
        for token in observers { NotificationCenter.default.removeObserver(token) }
        observers.removeAll()
        audio?.stop()
        if let source { audio?.disconnectNodeOutput(source); audio?.detach(source) }
        source=nil
        audio=nil
        if wasActive { try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation) }
    }
}
#endif
