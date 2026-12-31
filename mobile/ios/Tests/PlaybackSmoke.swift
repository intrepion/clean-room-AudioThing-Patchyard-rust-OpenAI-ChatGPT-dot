import Foundation

@MainActor final class FakeDriver: OutputDriver {
    var onEvent: (@MainActor @Sendable (PlaybackEvent) -> Void)?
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
        let retired=driver.onEvent!
        retired(.interruptionEnded)
        precondition(player.state == .playing(48000) && driver.stops == 0)
        retired(.interruptionBegan)
        precondition(player.state == .interrupted(.interruptionBegan) && driver.stops == 1 && driver.engine == nil)
        retired(.interruptionEnded)
        precondition(driver.activations == 1 && player.state == .interrupted(.interruptionBegan))
        player.stop(); precondition(driver.stops == 1)
        driver.failStart=true;player.start()
        if case .failed=player.state {} else {preconditionFailure("Expected failed start")}
        precondition(driver.stops == 2)
        driver.failStart=false;driver.rate=1;player.start()
        if case .failed=player.state {} else {preconditionFailure("Expected unsupported rate")}
        precondition(driver.stops == 3)
        driver.rate=44100;player.start();precondition(player.state == .playing(44100))
        retired(.routeChanged)
        precondition(player.state == .playing(44100))
        let active=driver.onEvent!
        active(.routeChanged)
        precondition(player.state == .interrupted(.routeChanged) && driver.stops == 4 && driver.engine == nil)
        active(.mediaServicesReset)
        precondition(driver.stops == 4)
        driver.rate=96000;player.start()
        precondition(player.state == .playing(96000) && driver.activations == 5)
        driver.onEvent?(.mediaServicesReset)
        precondition(player.state == .interrupted(.mediaServicesReset) && driver.stops == 5)
        player.start();driver.onEvent?(.engineConfigurationChanged)
        precondition(player.state == .interrupted(.engineConfigurationChanged) && driver.stops == 6)
        player.stop();precondition(driver.stops == 6)
        let cancelled=FakeDriver(), cancelledPlayer=PlaybackController(driver:cancelled)
        cancelledPlayer.didChange={ [weak cancelledPlayer] state in if state == .starting { cancelledPlayer?.stop() } }
        cancelledPlayer.start()
        precondition(cancelledPlayer.state == .idle && cancelled.activations == 0 && cancelled.starts == 0)
        print("Native Swift playback lifecycle verified: stale events, route and service reset, explicit fresh sample rate, and cancelled startup; no device opened")
    }
}
