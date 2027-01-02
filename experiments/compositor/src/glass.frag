#version 100
//_DEFINES_
#ifdef EXTERNAL
#extension GL_OES_EGL_image_external : require
#endif
precision highp float;
#ifdef EXTERNAL
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
uniform vec2 extent;
uniform float radius;
uniform float sidebar;
uniform vec2 inset;
varying vec2 v_coords;

void main() {
    vec2 p = (v_coords - 0.5) * extent;
    vec2 q = abs(p) - extent * 0.5 + inset + radius;
    // A sidebar joins the content flush. Keep the bevel on its outer edge.
    if (sidebar > 0.5) q.x = -p.x - extent.x * 0.5 + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    if (d > 0.5) discard;
    vec2 normal = sign(p) * max(q, 0.0) / max(length(max(q, 0.0)), 0.001);
    float rim = smoothstep(-10.0, 0.0, d);
    // Refract the perimeter while keeping the center legible.
    float bevel = rim * rim;
    vec2 uv = v_coords - normal * (rim * 3.5 + bevel * 5.0) / extent;
    // Tall, narrow sidebars need a wider diffusion than the shallow shelf.
    float spread = extent.y > 250.0 && extent.x > 120.0 ? 2.9 : 1.0;
    vec2 dx = spread * vec2(3.2, 1.4) / extent;
    vec2 dy = spread * vec2(-1.4, 3.2) / extent;
    vec3 c = 0.2 * texture2D(tex, uv).rgb;
    c += 0.1 * (texture2D(tex, uv + dx).rgb + texture2D(tex, uv - dx).rgb
              + texture2D(tex, uv + dy).rgb + texture2D(tex, uv - dy).rgb
              + texture2D(tex, uv + dx + dy).rgb + texture2D(tex, uv - dx - dy).rgb
              + texture2D(tex, uv + dx - dy).rgb + texture2D(tex, uv - dx + dy).rgb);
    float glint = max(0.0, dot(normal, vec2(-0.52, -0.85)));
    float edge = smoothstep(-2.2, -0.4, d);
    float light = 0.025 + 0.08 * (1.0 - v_coords.y);
    float highlight = edge * (0.12 + 0.56 * glint) + bevel * 0.11;
    c = mix(c, vec3(0.96, 0.98, 1.0), light + highlight);
    c *= 1.0 - 0.13 * (rim - edge) * (1.0 - glint);
    float a = alpha * (1.0 - smoothstep(-0.5, 0.5, d));
    gl_FragColor = vec4(c * a, a);
}
