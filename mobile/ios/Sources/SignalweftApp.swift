#if os(iOS) && canImport(SwiftUI)
import SwiftUI
import UniformTypeIdentifiers

@main struct SignalweftApp: App {
    var body: some Scene { WindowGroup { RackScreen() } }
}
@MainActor struct RackScreen: View {
    @Environment(\.scenePhase) private var phase
    @State private var scene=RackScene.starter()
    @State private var playback:PlaybackState = .idle
    @State private var controller:PlaybackController?
    @State private var monitor=0.05
    @State private var pending:(UInt32,UInt8)?
    @State private var dragOrigin:SIMD2<Float>?
    @State private var feedback="Select a module or add one from the catalog."
    @State private var bufferingRate:UInt32=48000
    @State private var choosingPatch=false
    @State private var portableReview:PortablePatchReview?
    @State private var reviewedNode:UInt32?
    private let catalog=RackEngine.descriptors()

    var body: some View {
        ScrollView {
            VStack(alignment:.leading,spacing:12) {
                Text("SIGNALWEFT").font(.title2.bold()).foregroundStyle(.mint)
                Text("Native modular rack").font(.subheadline)
                GeometryReader { geometry in
                    ZStack(alignment:.topLeading) {
                        MetalRackView(scene:scene)
                            .accessibilityHidden(true)
                        ForEach(scene.nodes) { node in
                            VStack(spacing:0) {
                                Text(node.module.name).font(.caption2.bold()).lineLimit(2)
                                Spacer(minLength:0)
                            }
                            .frame(width:geometry.size.width*CGFloat(RackScene.width-0.02),
                                   height:geometry.size.height*CGFloat(RackScene.height))
                            .contentShape(Rectangle())
                            .position(x:geometry.size.width*CGFloat(node.point.x+RackScene.width/2),
                                      y:geometry.size.height*CGFloat(node.point.y+RackScene.height/2))
                            .gesture(DragGesture(minimumDistance:0,coordinateSpace:.named("rack"))
                                .onChanged { value in
                                    if dragOrigin==nil {dragOrigin=node.point}
                                    let origin=dragOrigin ?? node.point
                                    let next=origin+SIMD2(Float(value.translation.width/geometry.size.width),
                                                         Float(value.translation.height/geometry.size.height))
                                    _=scene.move(node.id,to:next)
                                }
                                .onEnded { _ in dragOrigin=nil })
                            .accessibilityLabel(node.module.name+", module \(node.id)")
                            .accessibilityAddTraits(.isButton)
                            .accessibilityAction {scene.selected=node.id}
                        }
                    }.coordinateSpace(name:"rack")
                }.aspectRatio(1.25,contentMode:.fit)
                HStack {
                    Menu("Add module") {
                        ForEach(catalog) { module in
                            Button(module.name) {edit { $0.add(module) }}
                        }
                    }.accessibilityLabel("Add a module from the catalog")
                    Menu("Select module") {
                        ForEach(scene.nodes){node in Button("\(node.module.name) \(node.id)") {scene.selected=node.id}}
                    }
                    Spacer()
                }
                if let selected=scene.nodes.first(where:{$0.id==scene.selected}) {
                    Text("\(selected.module.name) • \(selected.id)").font(.headline)
                    ForEach(Array(0..<selected.module.outputs),id:\.self) { port in
                        Button("Choose output \(Int(port)+1)") {pending=(selected.id,port);feedback="Choose destination input."}
                            .accessibilityLabel("\(selected.module.name) output \(Int(port)+1)")
                    }
                    ForEach(Array(0..<selected.module.inputs),id:\.self) { port in
                        Button("Connect input \(Int(port)+1)") {
                            guard let source=pending else{feedback="Choose an output first.";return}
                            edit { $0.connect(SceneCable(from:source.0,output:source.1,to:selected.id,input:port)) }
                        }.accessibilityLabel("Connect to \(selected.module.name) input \(Int(port)+1)")
                    }
                    HStack {
                        Button("Left"){nudge(selected,-0.03,0)};Button("Right"){nudge(selected,0.03,0)}
                        Button("Up"){nudge(selected,0,-0.03)};Button("Down"){nudge(selected,0,0.03)}
                    }.buttonStyle(.bordered)
                    Menu("Disconnect incoming cable") {
                        ForEach(Array(scene.cables.filter{$0.to==selected.id}.enumerated()),id:\.offset){ _,edge in
                            let source=scene.nodes.first(where:{$0.id==edge.from})?.module.name ?? "Module"
                            Button("\(source) #\(edge.from), output \(Int(edge.output)+1) to input \(Int(edge.input)+1)") {
                                edit {$0.disconnect(edge)}
                            }
                        }
                    }.disabled(!scene.cables.contains{$0.to==selected.id})
                    Button("Remove module",role:.destructive){edit {$0.remove(selected.id)}}
                }
                VStack(alignment:.leading,spacing:6) {
                    Text("Declared buffering").font(.caption.bold())
                    Picker("Buffering reference rate",selection:$bufferingRate) {
                        Text("44.1 kHz").tag(UInt32(44100))
                        Text("48 kHz").tag(UInt32(48000))
                        Text("96 kHz").tag(UInt32(96000))
                    }.pickerStyle(.segmented)
                    Button("Inspect declared buffering") {
                        guard !playbackActive,playback != .starting,let id=scene.selected else{return}
                        feedback="Module \(id): "+scene.inspectBuffering(id,rate:bufferingRate).description(rate:bufferingRate)
                    }.disabled(scene.selected==nil || playbackActive || playback == .starting)
                    Text("Reference-rate graph buffering only; unknown paths are not assumed zero.").font(.caption2)
                }
                Text(feedback).font(.caption).accessibilityLabel("Patch status: "+feedback)
                Divider()
                Text("Offline patch preview").font(.headline)
                Button("Review local patch JSON") { stop();choosingPatch=true }
                if let review=portableReview {
                    Text("\(review.nodes.count) modules, \(review.cables.count) cables, \(review.featureCount) optional features").font(.caption)
                    Menu("Inspect module") {
                        ForEach(review.nodes){node in
                            Button(review.previewLabel(node,catalog:catalog)){reviewedNode=node.id}
                        }
                    }
                    if let id=reviewedNode {
                        Text(verbatim:review.nodeDetails(id:id,catalog:catalog).joined(separator:"\n")).font(.caption).textSelection(.enabled)
                    }
                    Button("Close preview"){portableReview=nil;reviewedNode=nil}
                }
                Text("Read-only review; the active rack is unchanged and audio never starts automatically.").font(.caption2)
                Divider()
                Text(status).font(.caption).accessibilityLabel("Audio status: "+status)
                HStack {
                    Button(playbackActive ? "Stop audio":"Enable audio"){toggle()}.buttonStyle(.borderedProminent)
                    Slider(value:$monitor,in:0...0.2).accessibilityLabel("Monitor level")
                        .onChange(of:monitor){_,value in _=controller?.setMonitor(value)}
                }
                Text("Audio is off until enabled. Structural edits stop playback. No microphone access.").font(.caption)
            }.padding()
        }.preferredColorScheme(.dark)
        .fileImporter(isPresented:$choosingPatch,allowedContentTypes:[.json]){result in
            stop()
            do {
                let url=try result.get()
                let scoped=url.startAccessingSecurityScopedResource()
                defer{if scoped{url.stopAccessingSecurityScopedResource()}}
                let review=try PortablePatchReview.localFile(url)
                portableReview=review;reviewedNode=review.nodes.first?.id
                feedback="Local patch reviewed. Active rack unchanged."
            }catch{feedback="Unable to review selected patch. Active rack unchanged."}
        }
        .onChange(of:phase){_,next in if next != .active {stop()}}
        .onDisappear {stop()}
    }
    private func nudge(_ node:SceneNode,_ dx:Float,_ dy:Float) {
        _=scene.move(node.id,to:node.point+SIMD2(dx,dy))
    }
    private func edit(_ action:(inout RackScene)->Bool) {
        var candidate=scene
        if action(&candidate){stop();scene=candidate;pending=nil;feedback="Patch updated. Audio remains silent."}
        else{feedback="Edit rejected by the shared engine. Patch unchanged."}
    }
    private var playbackActive:Bool {if case .playing=playback{return true};return false}
    private var status:String {
        switch playback {case .idle:return "Silent";case .starting:return "Starting";case .playing(let rate):return "Monitoring at \(rate) Hz";case .interrupted(let event):return event.message+". Tap Enable audio to reconnect.";case .failed(let message):return "Audio unavailable: "+message}
    }
    private func toggle() {
        if playbackActive{stop();return}
        let driver=IOSAudioDriver()
        let player=PlaybackController(driver:driver)
        player.didChange={playback=$0}
        controller=player
        let patch=scene
        player.start(makeEngine:{rate in patch.makeEngine(rate:rate)})
        _=player.setMonitor(monitor)
    }
    private func stop(){controller?.stop();controller=nil;playback = .idle}
}
#endif
