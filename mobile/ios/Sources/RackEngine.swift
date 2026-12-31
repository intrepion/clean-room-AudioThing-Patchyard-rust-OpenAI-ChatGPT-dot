import CSignalweft

/// The owner must stop and join render callbacks before editing the graph or releasing the engine.
/// Only setMonitor may be called concurrently with one render callback.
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
