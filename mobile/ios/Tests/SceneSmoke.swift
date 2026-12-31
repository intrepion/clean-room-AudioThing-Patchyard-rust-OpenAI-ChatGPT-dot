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
        print("Swift rack geometry verified: \(initial.count) vertices, ports, cables, selection, and GPU layout")
    }
}
