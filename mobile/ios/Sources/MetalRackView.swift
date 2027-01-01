#if os(iOS) && canImport(MetalKit)
import SwiftUI
@preconcurrency import MetalKit

@MainActor struct MetalRackView: UIViewRepresentable {
    let scene: RackScene
    func makeCoordinator() -> Renderer { Renderer() }
    func makeUIView(context: Context) -> MTKView {
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.colorPixelFormat = .bgra8Unorm
        view.clearColor = MTLClearColor(red:0.045,green:0.065,blue:0.075,alpha:1)
        view.isPaused = true
        view.enableSetNeedsDisplay = true
        context.coordinator.configure(view)
        view.delegate = context.coordinator
        return view
    }
    func updateUIView(_ view: MTKView, context: Context) {
        context.coordinator.update(scene,device:view.device)
        view.setNeedsDisplay()
    }
    @MainActor final class Renderer: NSObject, @preconcurrency MTKViewDelegate {
        private var pipeline: MTLRenderPipelineState?
        private var queue: MTLCommandQueue?
        private var buffer: MTLBuffer?
        private var count=0
        private var lastScene: RackScene?
        func configure(_ view: MTKView) {
            guard let device=view.device else {return}
            queue=device.makeCommandQueue()
            let shader="""
            #include <metal_stdlib>
            using namespace metal;
            struct V {float2 position; float4 color;};
            struct Out {float4 position [[position]]; float4 color;};
            vertex Out rack_vertex(const device V *vertices [[buffer(0)]], uint index [[vertex_id]]) {
                return {float4(vertices[index].position,0,1),vertices[index].color};
            }
            fragment float4 rack_fragment(Out v [[stage_in]]) {return v.color;}
            """
            guard let library=try? device.makeLibrary(source:shader,options:nil) else {return}
            let descriptor=MTLRenderPipelineDescriptor()
            descriptor.vertexFunction=library.makeFunction(name:"rack_vertex")
            descriptor.fragmentFunction=library.makeFunction(name:"rack_fragment")
            descriptor.colorAttachments[0].pixelFormat=view.colorPixelFormat
            pipeline=try? device.makeRenderPipelineState(descriptor:descriptor)
        }
        func update(_ scene:RackScene,device:MTLDevice?) {
            guard lastScene != scene,let device else {return}
            let vertices=RackMesh.vertices(scene)
            buffer=vertices.withUnsafeBytes { bytes in
                guard let base=bytes.baseAddress else {return nil}
                return device.makeBuffer(bytes:base,length:bytes.count,options:.storageModeShared)
            }
            count=vertices.count
            lastScene=scene
        }
        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {view.setNeedsDisplay()}
        func draw(in view: MTKView) {
            guard let pass=view.currentRenderPassDescriptor,let drawable=view.currentDrawable,
                  let command=queue?.makeCommandBuffer(),
                  let encoder=command.makeRenderCommandEncoder(descriptor:pass) else {return}
            if let pipeline,let buffer,count>0 {
                encoder.setRenderPipelineState(pipeline)
                encoder.setVertexBuffer(buffer,offset:0,index:0)
                encoder.drawPrimitives(type:.triangle,vertexStart:0,vertexCount:count)
            }
            encoder.endEncoding()
            command.present(drawable)
            command.commit()
        }
    }
}
#endif
