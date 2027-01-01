import Foundation

@MainActor public protocol OutputDriver: AnyObject {
    var onEvent: (@MainActor @Sendable (PlaybackEvent) -> Void)? { get set }
    func activate() throws -> UInt32
    func start(_ engine: RackEngine) throws
    func stop()
}
public enum PlaybackEvent: Equatable, Sendable {
    case interruptionBegan, interruptionEnded, routeChanged, mediaServicesReset, engineConfigurationChanged
    public var message: String {
        switch self {
        case .interruptionBegan: return "Audio interrupted"
        case .interruptionEnded: return "Interruption ended"
        case .routeChanged: return "Audio route changed"
        case .mediaServicesReset: return "Media services reset"
        case .engineConfigurationChanged: return "Audio configuration changed"
        }
    }
}
public enum PlaybackState: Equatable {
    case idle, starting, playing(UInt32), interrupted(PlaybackEvent), failed(String)
}
public enum PlaybackError: Error { case unsupportedRate, monitorRejected, invalidBuffer }

/// Main-thread ownership. No device opens during initialization. A driver must
/// stop and join its render callbacks before returning from stop().
@MainActor public final class PlaybackController {
    public private(set) var state: PlaybackState = .idle
    private let driver: any OutputDriver
    private var engine: RackEngine?
    private var generation: UInt64=0
    public var didChange: (@MainActor (PlaybackState) -> Void)?
    public init(driver: any OutputDriver) { self.driver = driver }
    private func update(_ state: PlaybackState) {
        self.state=state
        didChange?(state)
    }
    public func start(makeEngine: (UInt32) -> RackEngine? = { RackEngine(sampleRate: $0) }) {
        switch state { case .playing, .starting: return; default: break }
        generation &+= 1
        let ticket=generation
        driver.onEvent={ [weak self] event in self?.handle(event,ticket:ticket) }
        update(.starting)
        guard generation == ticket, state == .starting else { return }
        do {
            let rate=try driver.activate()
            guard generation == ticket, state == .starting else { return }
            guard let candidate=makeEngine(rate) else { throw PlaybackError.unsupportedRate }
            guard candidate.setMonitor(0.05) else { throw PlaybackError.monitorRejected }
            engine=candidate
            try driver.start(candidate)
            guard generation == ticket, state == .starting else { return }
            update(.playing(rate))
        } catch {
            guard generation == ticket else { return }
            closeSession()
            update(.failed(String(describing:error)))
        }
    }
    public func setMonitor(_ value: Double) -> Bool { engine?.setMonitor(value) ?? false }
    private func closeSession() {
        generation &+= 1
        driver.onEvent=nil
        _=engine?.setMonitor(0)
        driver.stop()
        engine=nil
    }
    public func stop() {
        switch state {
        case .idle: return
        case .failed, .interrupted: update(.idle); return
        default: break
        }
        closeSession()
        update(.idle)
    }
    // Never auto-resume. Ignore delayed notifications from retired sessions.
    private func handle(_ event: PlaybackEvent, ticket: UInt64) {
        guard generation == ticket, event != .interruptionEnded else { return }
        switch state { case .playing, .starting: break; default: return }
        closeSession()
        update(.interrupted(event))
    }
}
