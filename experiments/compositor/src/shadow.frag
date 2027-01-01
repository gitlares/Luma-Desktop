precision highp float;
uniform vec2 size;
uniform float alpha;
varying vec2 v_coords;

// Two falloffs from a rounded window outline. The 40 point margin includes
// the downward offset. Skip the interior before evaluating either lobe.
void main() {
    vec2 p = (v_coords - 0.5) * size;
    vec2 halfSize = size * 0.5 - 40.0;
    vec2 q = abs(p) - halfSize + 18.0;
    if (max(q.x, q.y) < 0.0) discard;
    float edge = length(max(q, 0.0)) - 18.0;
    float contact = max(0.0, edge - 1.5);
    vec2 shifted = abs(p - vec2(0.0, 9.0)) - halfSize + 18.0;
    float spread = max(0.0, length(max(shifted, 0.0)) - 18.0);
    float a = alpha * (0.14 * exp2(-0.085 * contact * contact)
                     + 0.24 * exp2(-0.0058 * spread * spread));
    gl_FragColor = vec4(vec3(0.055, 0.027, 0.12) * a, a);
}
