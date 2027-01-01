// Linear DMA-BUF trial at 1:1. Premultiplied input, opaque XRGB scanout.
struct Scene {
    screen: vec4i, // width, height, scanout pitch in words, effects
    panel: vec4i,
    dock: vec4i,
    notes: vec4i,
    stride: vec4i, // negative for BGRA
    cursor: vec4i,
    damage: vec4i,
}
var<immediate> scene: Scene;
@group(0) @binding(0) var<storage, read_write> screen: array<u32>;
@group(0) @binding(1) var<storage, read> sky: array<u32>;
@group(0) @binding(2) var<storage, read> panel: array<u32>;
@group(0) @binding(3) var<storage, read> dock: array<u32>;
@group(0) @binding(4) var<storage, read> notes: array<u32>;
@group(0) @binding(5) var<storage, read> cursor: array<u32>;

fn inside(p: vec2i, r: vec4i) -> bool {
    return all(p >= r.xy) && all(p < r.xy + r.zw);
}
fn index(p: vec2i, r: vec4i, pitch: i32) -> i32 {
    return (p.y - r.y) * abs(pitch) + p.x - r.x;
}
fn over(bg: vec3f, word: u32, pitch: i32, opaque: i32) -> vec3f {
    let c = unpack4x8unorm(word | select(0u,0xff000000u,(scene.screen.w & opaque)!=0));
    return select(c.rgb, c.bgr, pitch < 0) + (1.0 - c.a) * bg;
}
fn behind(p: vec2i) -> vec3f {
    let r = scene.notes;
    var word = 0u;
    if (inside(p,r)) {
        word = notes[index(p,r,scene.stride.z)];
        // The wallpaper and shadow have zero weight below opaque pixels.
        if ((word >> 24u) == 255u || (scene.screen.w & 16) != 0) {
            return over(vec3f(0),word,scene.stride.z,16);
        }
    }
    var bg = unpack4x8unorm(sky[p.y * scene.screen.x + p.x]).rgb;
    if (r.z == 0) { return bg; }
    if ((scene.screen.w & 2) != 0 && inside(p, r + vec4i(-40, -40, 80, 80))) {
        let halfsize = vec2f(r.zw) * 0.5;
        let v = vec2f(p - r.xy) + 0.5 - halfsize;
        let q = abs(v) - halfsize + 18.0;
        if (max(q.x,q.y) >= 0.0) {
            let contact = max(0.0, length(max(q, vec2f(0))) - 19.5);
            let shifted = abs(v - vec2f(0,9)) - halfsize + 18.0;
            let spread = max(0.0, length(max(shifted, vec2f(0))) - 18.0);
            let a = 0.14*exp2(-0.085*contact*contact) + 0.24*exp2(-0.0058*spread*spread);
            bg = mix(bg, vec3f(0.055,0.027,0.12), a);
        }
    }
    if (inside(p,r)) {
        bg = over(bg,word,scene.stride.z,16);
    }
    return bg;
}
fn tap(v: vec2f, r: vec4i) -> vec3f {
    let a = clamp(v,vec2f(0),vec2f(r.zw-1));
    let l = vec2i(floor(a)) + r.xy;
    let h = min(l+1,r.xy+r.zw-1);
    let f = fract(a);
    return mix(mix(behind(l),behind(vec2i(h.x,l.y)),f.x),
               mix(behind(vec2i(l.x,h.y)),behind(h),f.x),f.y);
}
fn lens(bg: vec3f, p: vec2i, r: vec4i, radius: f32) -> vec3f {
    if ((scene.screen.w & 1) == 0 || !inside(p,r)) { return bg; }
    let size = vec2f(r.zw);
    let v = vec2f(p-r.xy)+0.5;
    let t = v-size*0.5;
    let q = abs(t)-size*0.5+radius;
    let z = max(q,vec2f(0));
    let d = length(z)+min(max(q.x,q.y),0.0)-radius;
    if (d>0.5) { return bg; }
    let normal = sign(t)*z/max(length(z),0.001);
    let rim = smoothstep(-10.0,0.0,d);
    let uv = v-normal*(rim*6.0)-0.5;
    let dx = vec2f(3.2,1.4);
    let dy = vec2f(-1.4,3.2);
    let c = 0.2*tap(uv,r) + 0.1*(tap(uv+dx,r)+tap(uv-dx,r)+tap(uv+dy,r)+tap(uv-dy,r)
        +tap(uv+dx+dy,r)+tap(uv-dx-dy,r)+tap(uv+dx-dy,r)+tap(uv-dx+dy,r));
    let glint = max(0.0,dot(normal,vec2f(-0.52,-0.85)));
    let frost = mix(c,vec3f(0.96,0.98,1.0),0.08+0.13*(1.0-v.y/size.y)+rim*(0.12+0.42*glint));
    return mix(bg,frost,1.0-smoothstep(-0.5,0.5,d));
}
@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let p = vec2i(id.xy)+scene.damage.xy;
    if (!inside(p,scene.damage)) { return; }
    var rgb = behind(p);
    if (inside(p,scene.dock)) {
        rgb = lens(rgb,p,scene.dock + vec4i(50,scene.cursor.z,-100,-scene.cursor.z-scene.cursor.w),f32(scene.stride.w));
        rgb = over(rgb,dock[index(p,scene.dock,scene.stride.y)],scene.stride.y,8);
    }
    if (inside(p,scene.panel)) {
        rgb = lens(rgb,p,vec4i(scene.panel.xyz,min(36,scene.panel.w)),0.0);
        rgb = over(rgb,panel[index(p,scene.panel,scene.stride.x)],scene.stride.x,4);
    }
    let arrow = vec4i(scene.cursor.xy,24,28);
    if (inside(p,arrow)) {
        rgb = over(rgb,cursor[index(p,arrow,24)],24,0);
    }
    screen[p.y * scene.screen.z + p.x] = pack4x8unorm(vec4f(rgb.bgr,1.0));
}
