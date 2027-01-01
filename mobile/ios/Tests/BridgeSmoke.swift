import Foundation
@main struct BridgeSmoke {
    static func main() {
        precondition(RackEngine(sampleRate: 1) == nil)
        let engine = RackEngine(sampleRate: 48000)!
        let descriptors=RackEngine.descriptors()
        let limiter=descriptors.first{$0.name=="Lookahead limiter"}!
        precondition(RackEngine.moduleDeclaredLatency(limiter.id,rate:44100)==221)
        precondition(RackEngine.moduleDeclaredLatency(limiter.id,rate:96000)==480)
        precondition(engine.declaredBuffering(2) == .known(earliest:0,latest:0))
        precondition(engine.declaredBuffering(0) == .unavailable)
        let band=descriptors.first{$0.name=="Stereo spectral band"}!
        let node=engine.add(band.id)!
        precondition(engine.declaredBuffering(node) == .disconnected)
        precondition(engine.connect(1,0,node,0))
        precondition(engine.connect(node,0,2,0))
        precondition(engine.declaredBuffering(2) == .known(earliest:0,latest:1024))
        precondition(engine.remove(node))
        // Separate explicit local-file review; no engine/device starts by itself.
        let portable=RackEngine(sampleRate:48000)!
        precondition(portable.setFrequency(1,330))
        let saved=portable.exportPortable()!
        let folder=FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString,isDirectory:true)
        try! FileManager.default.createDirectory(at:folder,withIntermediateDirectories:false)
        defer{try? FileManager.default.removeItem(at:folder)}
        let url=folder.appendingPathComponent("numeric.json")
        try! saved.write(to:url,options:.withoutOverwriting)
        let review=try! PortablePatchReview.localFile(url)
        precondition(review.nodes.count==2&&review.cables.count==2&&review.nodes.first?.frequency==330)
        let details=review.nodeDetails(id:1,catalog:RackEngine.descriptors())
        precondition(details.contains("Frequency 330.0 Hz"))
        precondition(details.contains(where:{$0.contains("#1:") && $0.contains("→ #2:")}))
        precondition(review.nodeDetails(id:999,catalog:[]).isEmpty)
        precondition(portable.exportPortable()==saved)
        precondition(portable.importPortable(review))
        precondition(portable.runtimeID(authored:1) != nil)
        precondition(portable.exportPortable()==saved)
        precondition(portable.add(0)==nil)
        precondition(PortablePatchReview(data:Data("invalid".utf8))==nil)
        precondition(portable.clear())
        var left = [Float](repeating: 0, count: 777)
        var right = left
        func render() {
            left.withUnsafeMutableBufferPointer { l in
                right.withUnsafeMutableBufferPointer { r in
                    precondition(engine.render(left: l.baseAddress!, right: r.baseAddress!, frames: l.count))
                }
            }
        }
        render()
        precondition(left.allSatisfy { $0 == 0 })
        precondition(engine.setMonitor(0.1))
        render()
        precondition(left == right && left.contains { abs($0) > 0.05 })
        precondition(engine.clear())
        let catalog = RackEngine.catalog()
        let osc = engine.add(UInt32(catalog.firstIndex(of:"Sine oscillator")!))!
        let monitor = engine.add(UInt32(catalog.firstIndex(of:"Stereo monitor")!))!
        precondition(engine.setFrequency(osc, 330))
        precondition(engine.connect(osc,0,monitor,0))
        precondition(!engine.connect(osc,0,osc,0))
        precondition(engine.setMonitor(0.1))
        render()
        precondition(left.contains { abs($0) > 0.05 } && right.allSatisfy { $0 == 0 })
        print("Swift bridge verified: \(catalog.count) modules, bounded stereo render and graph editing")
    }
}
