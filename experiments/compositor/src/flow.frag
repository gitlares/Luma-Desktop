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
uniform vec4 crop;
uniform vec4 crest;
uniform vec4 light;
uniform vec4 leftFlow;
uniform vec4 rightFlow;
uniform vec4 middleFlow;
uniform vec2 motion;
varying vec2 v_coords;

vec2 eddy(vec2 p, vec4 swirl, float power) {
    vec2 d = p - swirl.xy;
    float theta = power * swirl.z * exp(-dot(d,d)/(swirl.w*swirl.w));
    float c = cos(theta), s = sin(theta);
    return swirl.xy + mat2(c,s,-s,c)*d;
}
void main() {
    vec2 uv = (v_coords - crop.xy) / crop.zw;
    vec2 aspect = vec2(light.w,1.);
    vec2 p = (uv-.5)*aspect;
    float a = motion.x;
    float f = motion.y;
    vec2 q = p;
    q.y += a*(.078*sin(3.7*p.x+crest.x+1.5*p.y)+.054*sin(5.1*p.x+crest.y+2.9*p.y));
    q.x += a*.098*sin(3.6*q.y+crest.z+2.1*q.x);
    q = eddy(q,leftFlow,a*(.52+1.85*f));
    q = eddy(q,rightFlow,a*(.58+2.05*f));
    q = eddy(q,middleFlow,a*f*1.76);
    q.y += a*(.022+.036*f)*sin(6.*q.x+4.*q.y+crest.w+1.15*sin(5.*q.y+light.x));
    vec2 shift = (q-p)/aspect;
    vec2 st = uv/(uv+(1.-uv)*exp(-4.*shift));
    vec3 ink = texture2D(tex,st*crop.zw+crop.xy).rgb;
    float glow = sin(q.x*3.8+q.y*5.4+light.y+.65*cos(light.z+q.x*5.));
    ink *= 1.+a*.072*glow;
    ink += a*vec3(.055,.035,.06)*pow(.5+.5*glow,5.);
    gl_FragColor = vec4(ink,1.)*alpha;
}
