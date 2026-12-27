// One direction of a soft blur. With pick = 1 it first keeps only what glows.
precision highp float;
varying highp vec2 at;
uniform sampler2D tex;
uniform vec4 dir; // xy = step, z = pick
vec3 grab(vec2 p) {
    vec4 c = texture2D(tex, p);
    return c.rgb * mix(1.0, c.a, dir.z);
}
void main() {
    vec3 c = grab(at) * 0.227;
    c += (grab(at + dir.xy * 1.38) + grab(at - dir.xy * 1.38)) * 0.316;
    c += (grab(at + dir.xy * 3.23) + grab(at - dir.xy * 3.23)) * 0.070;
    gl_FragColor = vec4(c, 1.0);
}
