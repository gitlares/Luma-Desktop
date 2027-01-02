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
uniform vec2 spread;
uniform float opacity;
varying vec2 v_coords;
void main() {
    vec2 x = vec2(spread.x,0.);
    vec2 y = vec2(0.,spread.y);
    vec3 c = texture2D(tex,v_coords).rgb * .25;
    c += (texture2D(tex,v_coords+x).rgb+texture2D(tex,v_coords-x).rgb+
          texture2D(tex,v_coords+y).rgb+texture2D(tex,v_coords-y).rgb)*.125;
    c += (texture2D(tex,v_coords+x+y).rgb+texture2D(tex,v_coords-x-y).rgb+
          texture2D(tex,v_coords+x-y).rgb+texture2D(tex,v_coords-x+y).rgb)*.0625;
    gl_FragColor = vec4(c,1.)*(alpha*opacity);
}
