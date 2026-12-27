attribute vec3 pos;
attribute vec2 uv;
attribute vec4 nrm; // xyz = normal, w = how it takes light (see KIND_* in gfx.rs)
attribute vec4 col;
uniform mat4 mvp;
varying highp vec3 v_pos;
varying highp vec2 v_uv;
varying mediump vec4 v_nrm;
varying mediump vec4 v_col;
void main() {
    gl_Position = mvp * vec4(pos, 1.0);
    v_pos = pos;
    v_uv = uv;
    v_nrm = nrm;
    v_col = col / 255.0;
}
