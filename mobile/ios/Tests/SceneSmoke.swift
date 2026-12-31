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
        print("Swift rack geometry and transactional touch editor verified: \(initial.count) vertices, ports, cables, selection, and GPU layout")
    }
}
