// See-through things: shadows, light patches, rotor discs.
precision highp float;
varying highp vec3 v_pos;
varying highp vec2 v_uv;
varying mediump vec4 v_nrm;
varying mediump vec4 v_col;
void main() {
    gl_FragColor = v_col;
}
