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
    private let audio = AVAudioEngine()
    private var source: AVAudioSourceNode?
    private var observers: [NSObjectProtocol] = []
    public var interruption: (@MainActor () -> Void)?
    public init() {}
    public func activate() throws -> UInt32 {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback, mode: .default, options: [])
        try session.setActive(true)
        let rate = session.sampleRate
        guard rate.isFinite, rate >= 8000, rate <= 384000 else { throw PlaybackError.unsupportedRate }
        return UInt32(rate.rounded())
    }
    public func start(_ engine: RackEngine) throws {
        guard let format = AVAudioFormat(commonFormat: .pcmFormatFloat32,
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
        audio.prepare()
        try audio.start()
        let center = NotificationCenter.default
        for name in [AVAudioSession.interruptionNotification, AVAudioSession.routeChangeNotification,
                     AVAudioSession.mediaServicesWereResetNotification] {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in self?.interruption?() }
            })
        }
    }
    public func stop() {
        for token in observers { NotificationCenter.default.removeObserver(token) }
        observers.removeAll()
        audio.stop()
        if let source { audio.disconnectNodeOutput(source); audio.detach(source) }
        source = nil
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
#endif
