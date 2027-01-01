import CSignalweft
import Foundation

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
public struct PortableControl: Equatable { public let id:UInt32; public let value:Double }
public struct PortableNode: Equatable,Identifiable {
    public let id:UInt32; public let code:UInt32; public let x:UInt32; public let y:UInt32
    public let frequency:Double?; public let controls:[PortableControl]
}
public struct PortableCable: Equatable {
    public let from:UInt32; public let output:UInt8; public let to:UInt32; public let input:UInt8; public let gain:Double
}
public final class PortablePatchReview {
    public static let maxBytes=512*1024
    fileprivate let handle:OpaquePointer
    public init?(data:Data) {
        guard !data.isEmpty,data.count<=Self.maxBytes else{return nil}
        guard let p=data.withUnsafeBytes({raw in sw_patch_review_create(raw.bindMemory(to:UInt8.self).baseAddress,raw.count)})else{return nil}
        handle=p
    }
    deinit{sw_patch_review_destroy(handle)}
    public var featureCount:Int{Int(sw_patch_review_info(handle,2))}
    public var nodes:[PortableNode]{
        (0..<sw_patch_review_info(handle,0)).map{n in
            let hz=sw_patch_review_frequency(handle,n)
            let controls=(0..<sw_patch_review_node(handle,n,4)).map{c in PortableControl(id:sw_patch_review_control_id(handle,n,c),value:sw_patch_review_control_value(handle,n,c))}
            return PortableNode(id:sw_patch_review_node(handle,n,0),code:sw_patch_review_node(handle,n,1),x:sw_patch_review_node(handle,n,2),y:sw_patch_review_node(handle,n,3),frequency:hz.isFinite ? hz:nil,controls:controls)
        }
    }
    public var cables:[PortableCable]{
        (0..<sw_patch_review_info(handle,1)).map{c in
            PortableCable(from:sw_patch_review_cable(handle,c,0),output:UInt8(sw_patch_review_cable(handle,c,1)),to:sw_patch_review_cable(handle,c,2),input:UInt8(sw_patch_review_cable(handle,c,3)),gain:sw_patch_review_gain(handle,c))
        }
    }
    public func previewLabel(_ node:PortableNode,catalog:[RackModule])->String {
        let name=catalog.first(where:{$0.id==node.code})?.name ?? "Module code \(node.code)"
        return "\(name) #\(node.id)"
    }
    public func nodeDetails(id:UInt32,catalog:[RackModule])->[String] {
        guard let node=nodes.first(where:{$0.id==id})else{return []}
        var lines=[previewLabel(node,catalog:catalog),"Anchor \(node.x), \(node.y)"]
        if let hz=node.frequency{lines.append("Frequency \(hz) Hz")}
        lines += node.controls.map{"Control \($0.id): \($0.value)"}
        lines += cables.filter{$0.from==id || $0.to==id}.map{"#\($0.from):\($0.output) → #\($0.to):\($0.input), gain \($0.gain)"}
        return lines
    }
    /// Explicit caller-selected local URL only, no automatic file discovery.
    public static func localFile(_ url:URL)throws->PortablePatchReview {
        guard url.isFileURL else{throw CocoaError(.fileReadUnsupportedScheme)}
        let values=try url.resourceValues(forKeys:[.isRegularFileKey,.isSymbolicLinkKey,.fileSizeKey])
        guard values.isRegularFile==true,values.isSymbolicLink != true,(values.fileSize ?? Self.maxBytes+1)<=Self.maxBytes else{throw CocoaError(.fileReadTooLarge)}
        let file=try FileHandle(forReadingFrom:url);defer{try? file.close()}
        var data=Data()
        while let chunk=try file.read(upToCount:min(65536,Self.maxBytes+1-data.count)),!chunk.isEmpty{
            data.append(chunk);if data.count>Self.maxBytes{throw CocoaError(.fileReadTooLarge)}
        }
        guard let result=PortablePatchReview(data:data)else{throw CocoaError(.fileReadCorruptFile)}
        return result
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
    /// Stop and join the render callback before importing/exporting.
    public func importPortable(_ review:PortablePatchReview)->Bool{sw_patch_import_review(handle,review.handle) != 0}
    public func runtimeID(authored:UInt32)->UInt32?{let id=sw_patch_runtime_id(handle,authored);return id==0 ? nil:id}
    public func exportPortable()->Data?{
        let count=sw_patch_export_prepare(handle)
        guard count>0,count<=PortablePatchReview.maxBytes,let ptr=sw_patch_export_ptr(handle)else{return nil}
        return Data(bytes:ptr,count:count)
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
