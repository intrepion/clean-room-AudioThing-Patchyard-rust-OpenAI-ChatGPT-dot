import Foundation

public struct SceneNode: Identifiable, Equatable {
    public let id: UInt32
    public let module: RackModule
    public var point: SIMD2<Float>
}
public struct SceneCable: Equatable {
    public let from: UInt32
    public let output: UInt8
    public let to: UInt32
    public let input: UInt8
}
public struct RackScene: Equatable {
    public static let width: Float = 0.38
    public static let height: Float = 0.28
    public var nodes: [SceneNode]
    public var cables: [SceneCable]
    public var selected: UInt32?
    public var nextId: UInt32 = 3
    public static func starter(catalog: [RackModule] = RackEngine.descriptors()) -> RackScene {
        let osc = catalog.first { $0.name == "Sine oscillator" }!
        let output = catalog.first { $0.name == "Stereo monitor" }!
        return RackScene(nodes:[
            SceneNode(id:1,module:osc,point:SIMD2(0.07,0.13)),
            SceneNode(id:2,module:output,point:SIMD2(0.55,0.13))
        ],cables:[
            SceneCable(from:1,output:0,to:2,input:0),
            SceneCable(from:1,output:0,to:2,input:1)
        ],selected:nil)
    }
    public func port(_ id: UInt32, index: UInt8, output: Bool) -> SIMD2<Float>? {
        guard let node=nodes.first(where:{$0.id==id}),
              index < (output ? node.module.outputs : node.module.inputs) else { return nil }
        return node.point + SIMD2(output ? Self.width-0.02 : 0.02, 0.12+Float(index)*0.035)
    }
    public func makeEngine(rate:UInt32=48000)->RackEngine? { buildEngine(rate:rate)?.engine }
    public func inspectBuffering(_ sceneId:UInt32,rate:UInt32=48000)->DeclaredBuffering {
        guard let built=buildEngine(rate:rate),let id=built.ids[sceneId] else{return .unavailable}
        return built.engine.declaredBuffering(id)
    }
    private func buildEngine(rate:UInt32)->(engine:RackEngine,ids:[UInt32:UInt32])? {
        guard let engine=RackEngine(sampleRate:rate),engine.clear() else{return nil}
        var ids=[UInt32:UInt32]()
        for node in nodes {
            guard ids[node.id]==nil,let id=engine.add(node.module.id) else{return nil}
            ids[node.id]=id
        }
        for edge in cables {
            guard let from=ids[edge.from],let to=ids[edge.to],
                  engine.connect(from,edge.output,to,edge.input) else{return nil}
        }
        return (engine,ids)
    }
    public mutating func add(_ module:RackModule)->Bool {
        guard nodes.count<6,nextId<UInt32.max else{return false}
        let candidates=(0..<6).map{ i in SIMD2<Float>(i%2==0 ? 0.07:0.55,0.13+Float(i/2)*0.29)}
        guard let point=candidates.first(where:{p in nodes.allSatisfy{node in abs(node.point.x-p.x)>=Self.width||abs(node.point.y-p.y)>=Self.height}}) else{return false}
        var draft=self
        draft.nodes.append(SceneNode(id:nextId,module:module,point:point))
        draft.selected=nextId;draft.nextId+=1
        guard draft.makeEngine() != nil else{return false}
        self=draft;return true
    }
    public mutating func remove(_ id:UInt32)->Bool {
        guard nodes.contains(where:{$0.id==id}) else{return false}
        var draft=self;draft.nodes.removeAll{$0.id==id};draft.cables.removeAll{$0.from==id||$0.to==id}
        if draft.selected==id {draft.selected=nil}
        guard draft.makeEngine() != nil else{return false}
        self=draft;return true
    }
    public mutating func connect(_ edge:SceneCable)->Bool {
        guard cables.count<64,!cables.contains(edge),
              port(edge.from,index:edge.output,output:true) != nil,
              port(edge.to,index:edge.input,output:false) != nil else{return false}
        var draft=self;draft.cables.append(edge)
        guard draft.makeEngine() != nil else{return false}
        self=draft;return true
    }
    public mutating func disconnect(_ edge:SceneCable)->Bool {
        guard cables.contains(edge) else{return false}
        var draft=self;draft.cables.removeAll{$0==edge}
        guard draft.makeEngine() != nil else{return false}
        self=draft;return true
    }
    public mutating func move(_ id:UInt32,to point:SIMD2<Float>)->Bool {
        guard point.x.isFinite,point.y.isFinite,let index=nodes.firstIndex(where:{$0.id==id}) else{return false}
        nodes[index].point=SIMD2(min(1-Self.width-0.02,max(0.02,point.x)),min(1-Self.height-0.02,max(0.12,point.y)))
        selected=id
        return true
    }

}
public struct RackVertex {
    public var position: SIMD2<Float>
    public var color: SIMD4<Float>
}

public enum RackMesh {
    public static func vertices(_ scene: RackScene) -> [RackVertex] {
        let bg=SIMD4<Float>(0.045,0.065,0.075,1),card=SIMD4<Float>(0.17,0.24,0.24,1)
        let header=SIMD4<Float>(0.08,0.13,0.14,1),green=SIMD4<Float>(0.34,0.82,0.64,1)
        let gold=SIMD4<Float>(0.85,0.73,0.42,1)
        var result=[RackVertex]();result.reserveCapacity(512)
        func vertex(_ p:SIMD2<Float>,_ color:SIMD4<Float>) {
            result.append(RackVertex(position:SIMD2(p.x*2-1,1-p.y*2),color:color))
        }
        func rect(_ p:SIMD2<Float>,_ size:SIMD2<Float>,_ color:SIMD4<Float>) {
            let a=p,b=p+SIMD2(size.x,0),c=p+size,d=p+SIMD2(0,size.y)
            for point in [a,b,c,a,c,d] { vertex(point,color) }
        }
        func line(_ a:SIMD2<Float>,_ b:SIMD2<Float>) {
            let delta=b-a,length=max(0.001,sqrt(delta.x*delta.x+delta.y*delta.y)),offset=SIMD2(-delta.y,delta.x)*(0.003/length)
            for p in [a+offset,a-offset,b-offset,a+offset,b-offset,b+offset] {vertex(p,gold)}
        }
        rect(SIMD2(0,0),SIMD2(1,1),bg)
        rect(SIMD2(0,0),SIMD2(1,0.11),header)
        for node in scene.nodes {
            if scene.selected==node.id {rect(node.point-SIMD2(0.006,0.006),SIMD2(RackScene.width+0.012,RackScene.height+0.012),green)}
            rect(node.point,SIMD2(RackScene.width,RackScene.height),card)
            rect(node.point,SIMD2(RackScene.width,0.085),header)
            for (out,count) in [(false,node.module.inputs),(true,node.module.outputs)] {
                for index in 0..<count {
                    if let p=scene.port(node.id,index:index,output:out) { rect(p-SIMD2(0.012,0.012),SIMD2(0.024,0.024),gold) }
                }
            }
        }
        for cable in scene.cables {
            if let a=scene.port(cable.from,index:cable.output,output:true),
               let b=scene.port(cable.to,index:cable.input,output:false) {line(a,b)}
        }
        return result
    }
}
