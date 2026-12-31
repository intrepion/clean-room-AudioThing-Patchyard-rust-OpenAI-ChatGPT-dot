import Foundation

@MainActor final class FakeDriver: OutputDriver {
    var activations=0, starts=0, stops=0
    var rate:UInt32=48000
    var failStart=false
    var engine:RackEngine?
    func activate() throws -> UInt32 { activations += 1; return rate }
    func start(_ engine:RackEngine) throws {
        starts += 1
        if failStart { throw PlaybackError.invalidBuffer }
        self.engine=engine
    }
    func stop() { stops += 1; engine=nil }
}
@main @MainActor struct PlaybackSmoke {
    static func main() {
        let driver=FakeDriver(), player=PlaybackController(driver:driver)
        precondition(player.state == .idle && driver.activations == 0)
        player.start()
        precondition(player.state == .playing(48000) && driver.activations == 1)
        player.start(); precondition(driver.starts == 1)
        precondition(player.setMonitor(0.1))
        var l=[Float](repeating:0,count:777),r=l
        l.withUnsafeMutableBufferPointer { left in
            r.withUnsafeMutableBufferPointer { right in
                precondition(driver.engine!.render(left:left.baseAddress!,right:right.baseAddress!,frames:left.count))
            }
        }
        precondition(l == r && l.contains {abs($0)>0.05})
        player.interrupted()
        precondition(player.state == .idle && driver.stops == 1 && driver.engine == nil)
        player.stop(); precondition(driver.stops == 1)
        driver.failStart=true;player.start()
        if case .failed=player.state {} else {preconditionFailure("Expected failed start")}
        precondition(driver.stops == 2)
        driver.failStart=false;driver.rate=1;player.start()
        if case .failed=player.state {} else {preconditionFailure("Expected unsupported rate")}
        precondition(driver.stops == 3)
        driver.rate=44100;player.start();precondition(player.state == .playing(44100))
        player.stop();precondition(driver.stops == 4)
        print("Native Swift playback lifecycle verified with mock driver; no device opened")
    }
}
