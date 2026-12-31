struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
    let vertex = array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.))[i];
    return Vertex(vec4(vertex,0.,1.),vec2((vertex.x+1.)*.5,(1.-vertex.y)*.5));
}
fn box(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->bool {
    return all(p>=a)&&all(p<=b);
}
fn line(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->f32 {
    let v=b-a;
    return length(p-a-v*clamp(dot(p-a,v)/dot(v,v),0.,1.));
}
@fragment fn fs(v:Vertex)->@location(0) vec4<f32>{
    let p=v.uv;
    var color=vec3(.045,.065,.075);
    let grid=fract(p*vec2(48.,30.));
    if(grid.x<.028&&grid.y<.045){color=vec3(.12,.17,.18);}
    if(box(p,vec2(0.,0.),vec2(1.,.105))){color=vec3(.08,.13,.14);}
    if(box(p,vec2(.025,.027),vec2(.046,.077))){color=vec3(.34,.82,.64);}
    if(box(p,vec2(.056,.039),vec2(.19,.065))){color=vec3(.55,.65,.62);}
    if(box(p,vec2(.77,.027),vec2(.97,.077))){color=vec3(.12,.19,.20);}
    if(box(p,vec2(.02,.15),vec2(.22,.94))){color=vec3(.07,.105,.115);}
    for(var k=0u;k<7u;k++){
        let y=.19+f32(k)*.086;
        if(box(p,vec2(.04,y),vec2(.20,y+.055))){color=vec3(.12,.18,.19);}
    }
    for(var k=0u;k<2u;k++){
        let x=.28+f32(k)*.32;
        if(box(p,vec2(x,.22),vec2(x+.24,.68))){color=vec3(.17,.24,.24);}
        if(box(p,vec2(x+.006,.23),vec2(x+.234,.31))){color=vec3(.20,.33,.31);}
        if(box(p,vec2(x+.03,.37),vec2(x+.21,.391))){color=vec3(.07,.11,.12);}
        if(box(p,vec2(x+.03,.37),vec2(x+.115,.391))){color=vec3(.34,.82,.64);}
        if(distance(p,vec2(x+.04,.60))<.012||distance(p,vec2(x+.20,.60))<.012){color=vec3(.85,.73,.42);}
    }
    if(line(p,vec2(.48,.60),vec2(.64,.60))<.004){color=vec3(.85,.73,.42);}
    if(box(p,vec2(.27,.78),vec2(.94,.94))){
        color=vec3(.07,.105,.12);
        let wave=.86+.035*sin(p.x*80.);
        if(abs(p.y-wave)<.003){color=vec3(.34,.82,.64);}
    }
    return vec4(color,1.);
}
