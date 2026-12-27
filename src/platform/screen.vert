attribute vec2 pos;
varying highp vec2 at;
void main() {
    at = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.0, 1.0);
}
