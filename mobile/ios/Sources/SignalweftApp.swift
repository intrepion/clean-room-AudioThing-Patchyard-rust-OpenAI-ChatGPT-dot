#if os(iOS) && canImport(SwiftUI)
import SwiftUI

@main struct SignalweftApp: App {
    var body: some Scene { WindowGroup { RackScreen() } }
}

@MainActor struct RackScreen: View {
    @Environment(\.scenePhase) private var phase
    @State private var scene=RackScene.starter()
    @State private var playback:PlaybackState = .idle
    @State private var controller:PlaybackController?
    @State private var monitor=0.05

    var body: some View {
        VStack(alignment:.leading,spacing:12) {
            Text("SIGNALWEFT").font(.title2.bold()).foregroundStyle(.mint)
            Text("Native modular rack").font(.subheadline)
            GeometryReader { geometry in
                ZStack(alignment:.topLeading) {
                    MetalRackView(scene:scene)
                    ForEach(scene.nodes) { node in
                        Text(node.module.name)
                            .font(.caption2.bold()).lineLimit(2)
                            .frame(width:geometry.size.width*CGFloat(RackScene.width-0.03))
                            .position(x:geometry.size.width*CGFloat(node.point.x+RackScene.width/2),
                                      y:geometry.size.height*CGFloat(node.point.y+0.04))
                    }
                }
            }.aspectRatio(1.4,contentMode:.fit)
            Text(status).font(.caption).accessibilityLabel("Audio status: "+status)
            HStack {
                Button(playbackActive ? "Stop audio":"Enable audio") { toggle() }
                    .buttonStyle(.borderedProminent)
                Slider(value:$monitor,in:0...0.2).accessibilityLabel("Monitor level")
                    .onChange(of:monitor) { _,value in _=controller?.setMonitor(value) }
            }
            Text("Audio is off until enabled. No microphone access.").font(.caption)
            Spacer()
        }
        .padding().preferredColorScheme(.dark)
        .onChange(of:phase) { _,next in if next != .active {stop()} }
        .onDisappear {stop()}
    }
    private var playbackActive:Bool { if case .playing=playback{return true};return false }
    private var status:String {
        switch playback {case .idle:return "Silent";case .starting:return "Starting";case .playing(let rate):return "Monitoring at \(rate) Hz";case .failed(let message):return "Audio unavailable: "+message}
    }
    private func toggle() {
        if playbackActive {stop();return}
        let driver=IOSAudioDriver()
        let player=PlaybackController(driver:driver)
        player.didChange={ playback=$0 }
        driver.interruption={ [weak player] in player?.interrupted() }
        controller=player
        player.start()
        _=player.setMonitor(monitor)
    }
    private func stop(){controller?.stop();controller=nil;playback = .idle}
}
#endif
