struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}
@vertex fn vs(@location(0) position: vec2<f32>, @location(1) color: vec3<f32>) -> Vertex {
    return Vertex(vec4(position,0.,1.),color);
}
@fragment fn fs(v:Vertex)->@location(0) vec4<f32>{
    return vec4(v.color,1.);
}
