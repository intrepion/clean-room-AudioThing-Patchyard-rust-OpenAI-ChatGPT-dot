import CSignalweft

/// The owner must stop and join render callbacks before editing the graph or releasing the engine.
/// Only setMonitor may be called concurrently with one render callback.
public struct RackModule: Equatable, Identifiable {
    public let id: UInt32
    public let name: String
    public let inputs: UInt8
    public let outputs: UInt8
}
public enum DeclaredBuffering: Equatable {
    case known(earliest: UInt32, latest: UInt32)
    case unknown, disconnected, unavailable
    public init(packed: Int64) {
        switch packed {
        case -1: self = .unknown
        case -2: self = .disconnected
        case 0...Int64.max:
            let value=UInt64(packed)
            self = .known(earliest:UInt32(value >> 32),latest:UInt32(value & 0xffffffff))
        default: self = .unavailable
        }
    }
    public func description(rate:UInt32)->String {
        switch self {
        case let .known(earliest,latest):return "Declared \(earliest)–\(latest) frames at \(rate) Hz"
        case .unknown:return "Declared buffering unknown"
        case .disconnected:return "No connected audio path"
        case .unavailable:return "Buffering unavailable"
        }
    }
}
public final class RackEngine {
    private let handle: OpaquePointer
    public let sampleRate: UInt32
    public init?(sampleRate: UInt32) {
        guard let pointer = sw_create(sampleRate) else { return nil }
        self.handle = pointer
        self.sampleRate = sampleRate
    }
    deinit { sw_destroy(handle) }
    public static func catalog() -> [String] {
        (0..<sw_module_count()).map { code in
            guard let pointer = sw_module_name_ptr(code) else { return "" }
            return String(decoding: UnsafeBufferPointer(start: pointer, count: sw_module_name_len(code)), as: UTF8.self)
        }
    }
    public static func descriptors() -> [RackModule] {
        catalog().enumerated().map { i,name in let code=UInt32(i); return RackModule(id:code,name:name,inputs:sw_module_inputs(code),outputs:sw_module_outputs(code)) }
    }
    public static func moduleDeclaredLatency(_ code:UInt32,rate:UInt32)->UInt32? {
        let value=sw_module_declared_latency_frames(code,rate);return value<0 ? nil : UInt32(value)
    }
    /// The owner must stop and join rendering before querying the graph.
    public func declaredBuffering(_ id:UInt32)->DeclaredBuffering {
        DeclaredBuffering(packed:sw_declared_path_latency(handle,id))
    }
    public func clear() -> Bool { sw_clear(handle) != 0 }
    public func add(_ code: UInt32) -> UInt32? { let id=sw_add(handle,code); return id == 0 ? nil : id }
    public func remove(_ id: UInt32) -> Bool { sw_remove(handle,id) != 0 }
    public func connect(_ from: UInt32, _ out: UInt8, _ to: UInt32, _ input: UInt8, gain: Double = 1) -> Bool {
        sw_connect(handle,from,out,to,input,gain) != 0
    }
    public func disconnect(_ from: UInt32, _ out: UInt8, _ to: UInt32, _ input: UInt8) -> Bool {
        sw_disconnect(handle,from,out,to,input) != 0
    }
    public func setFrequency(_ id: UInt32, _ hz: Double) -> Bool { sw_frequency(handle,id,hz) != 0 }
    public func setMonitor(_ gain: Double) -> Bool { sw_monitor(handle,gain) != 0 }
    public func render(left: UnsafeMutablePointer<Float>, right: UnsafeMutablePointer<Float>, frames: Int) -> Bool {
        guard frames >= 0 && frames <= 16384 else { return false }
        return sw_render_planar(handle,left,right,frames) != 0
    }
}
