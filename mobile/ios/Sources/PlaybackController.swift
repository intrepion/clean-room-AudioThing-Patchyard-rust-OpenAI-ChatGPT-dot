import Foundation

@MainActor public protocol OutputDriver: AnyObject {
    func activate() throws -> UInt32
    func start(_ engine: RackEngine) throws
    func stop()
}
public enum PlaybackState: Equatable {
    case idle, starting, playing(UInt32), failed(String)
}
public enum PlaybackError: Error { case unsupportedRate, monitorRejected, invalidBuffer }

/// Main-thread ownership. No device opens during initialization. A driver must
/// stop and join its render callbacks before returning from stop().
@MainActor public final class PlaybackController {
    public private(set) var state: PlaybackState = .idle
    private let driver: any OutputDriver
    private var engine: RackEngine?
    public var didChange: (@MainActor (PlaybackState) -> Void)?
    public init(driver: any OutputDriver) { self.driver = driver }
    private func update(_ state: PlaybackState) {
        self.state=state
        didChange?(state)
    }
    public func start(makeEngine: (UInt32) -> RackEngine? = { RackEngine(sampleRate: $0) }) {
        switch state { case .playing, .starting: return; default: break }
        update(.starting)
        do {
            let rate=try driver.activate()
            guard let candidate=makeEngine(rate) else { throw PlaybackError.unsupportedRate }
            guard candidate.setMonitor(0.05) else { throw PlaybackError.monitorRejected }
            engine=candidate
            try driver.start(candidate)
            update(.playing(rate))
        } catch {
            _=engine?.setMonitor(0)
            driver.stop()
            engine=nil
            update(.failed(String(describing:error)))
        }
    }
    public func setMonitor(_ value: Double) -> Bool { engine?.setMonitor(value) ?? false }
    public func stop() {
        switch state {
        case .idle: return
        case .failed: update(.idle); return
        default: break
        }
        _=engine?.setMonitor(0)
        driver.stop()
        engine=nil
        update(.idle)
    }
    // Interruptions and route changes stop; never reacquire or auto-resume.
    public func interrupted() { stop() }
}
