@main struct SceneSmoke {
    static func main() {
        var scene=RackScene.starter()
        precondition(scene.nodes.count==2 && scene.cables.count==2)
        precondition(scene.nodes[0].module.outputs==1 && scene.nodes[1].module.inputs==2)
        precondition(scene.port(1,index:3,output:true)==nil)
        let initial=RackMesh.vertices(scene)
        precondition(initial.count>40 && initial.count.isMultiple(of:6))
        precondition(MemoryLayout<RackVertex>.stride==32)
        precondition(initial.allSatisfy {$0.position.x >= -1 && $0.position.x <= 1 && $0.position.y >= -1 && $0.position.y <= 1})
        scene.selected=1
        precondition(RackMesh.vertices(scene).count==initial.count+6)
        let catalog=RackEngine.descriptors()
        let gain=catalog.first{$0.name=="Gain / mute"}!
        precondition(scene.add(gain))
        let id=scene.selected!
        let before=scene
        precondition(!scene.connect(SceneCable(from:id,output:0,to:id,input:0)) && scene==before)
        precondition(scene.connect(SceneCable(from:1,output:0,to:id,input:0)))
        precondition(scene.connect(SceneCable(from:id,output:0,to:2,input:0)))
        precondition(scene.move(id,to:SIMD2(10,-10)))
        precondition(scene.nodes.first{$0.id==id}!.point.x<=0.6)
        precondition(scene.makeEngine() != nil)
        precondition(scene.remove(id) && scene.cables.count==2)
        precondition(scene.disconnect(scene.cables[0]) && scene.cables.count==1)
        // Scene IDs can have holes, while a freshly compiled engine assigns
        // new IDs. Inspection must use the graph's explicit mapping.
        var inspect=RackScene.starter()
        precondition(inspect.add(catalog.first{$0.name=="Gain / mute"}!))
        let removed=inspect.selected!;precondition(inspect.remove(removed))
        precondition(inspect.add(catalog.first{$0.name=="Stereo spectral band"}!))
        let band=inspect.selected!;precondition(band>removed)
        precondition(inspect.inspectBuffering(band) == .disconnected)
        precondition(inspect.connect(SceneCable(from:1,output:0,to:band,input:0)))
        precondition(inspect.inspectBuffering(band) == .known(earliest:1024,latest:1024))
        precondition(inspect.inspectBuffering(removed) == .unavailable)
        precondition(inspect.inspectBuffering(band).description(rate:48000)=="Declared 1024–1024 frames at 48000 Hz")
        precondition(DeclaredBuffering.unknown.description(rate:48000)=="Declared buffering unknown")
        precondition(DeclaredBuffering.disconnected.description(rate:48000)=="No connected audio path")
        precondition(DeclaredBuffering.unavailable.description(rate:48000)=="Buffering unavailable")
        print("Swift rack geometry and transactional touch editor verified: \(initial.count) vertices, ports, cables, selection, and GPU layout")
    }
}
