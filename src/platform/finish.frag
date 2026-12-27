// Scene + glow, brights rolled off gently, corners a touch darker.
precision highp float;
varying highp vec2 at;
uniform sampler2D tex;
uniform sampler2D near_glow;
uniform sampler2D far_glow;
void main() {
    vec3 c = texture2D(tex, at).rgb;
    c += texture2D(near_glow, at).rgb * 0.45 + texture2D(far_glow, at).rgb * 0.65;
    vec3 over = max(c - 0.75, 0.0);
    c = min(c, 0.75) + over / (1.0 + over * 2.2);
    vec2 d = at - 0.5;
    gl_FragColor = vec4(c * (1.0 - dot(d, d) * 0.45), 1.0);
}
