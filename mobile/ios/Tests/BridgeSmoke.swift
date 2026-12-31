@main struct BridgeSmoke {
    static func main() {
        precondition(RackEngine(sampleRate: 1) == nil)
        let engine = RackEngine(sampleRate: 48000)!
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
