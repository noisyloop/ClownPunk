// The one shader every 3D surface goes through. gfx.rs puts "#define HIGH",
// "#define MIRROR" or nothing (low graphics), plus LIGHTS, in front of it.
precision highp float;
varying highp vec3 v_pos;
varying highp vec2 v_uv;
varying mediump vec4 v_nrm;
varying mediump vec4 v_col;
uniform sampler2D tex;       // rg = bumps, b = brightness (0.5 = unchanged), a = polish
uniform sampler2D mirror;    // the scene upside down (HIGH only)
uniform vec4 cam;            // xyz = camera
uniform vec4 fog;            // rgb, w = 1 indoors
uniform vec4 screen;         // xy = 1 / size in pixels
uniform vec4 surface;        // x = gloss, y = mirror strength, z = bump strength, w = puddles
uniform vec4 lights[LIGHTS]; // xyz, w = reach
uniform vec4 tints[LIGHTS];

const vec3 MOON = vec3(-0.356, 0.814, 0.458);

// What a shiny surface "sees": night sky above, a band of city neon at the horizon.
vec3 surroundings(vec3 r) {
    float band = exp(-abs(r.y - 0.08) * 6.0);
    float a = atan(r.z, r.x) * 3.0;
    vec3 neon = vec3(0.5 + 0.5 * sin(a), 0.35 + 0.35 * sin(a * 1.7 + 2.0), 0.6 + 0.4 * sin(a * 1.3 + 4.0));
    float strips = 0.35 + 0.65 * smoothstep(0.2, 0.9, sin(a * 7.0) * 0.5 + 0.5);
    return neon * band * strips * 0.8 + mix(vec3(0.05, 0.03, 0.09), vec3(0.03, 0.03, 0.10), clamp(r.y, 0.0, 1.0));
}

void main() {
#ifdef MIRROR
    if (v_pos.y < 0.09) discard;
#endif
    float dist = length(v_pos - cam.xyz);
    float haze = clamp((dist - 50.0) / 280.0, 0.0, 1.0);
    float kind = v_nrm.w;
    if (kind > 0.5) {
        // Its own light: neon (1) hazes a little, sky (2) and flat (3) not at all.
        vec3 c = v_col.rgb;
        float glow = 0.0;
        if (kind < 1.5) {
            c = mix(c, fog.rgb, haze * 0.7);
            glow = 1.0 - haze * 0.5;
        } else if (kind > 2.5) {
            glow = 0.35;
        }
        gl_FragColor = vec4(c, glow);
        return;
    }

    vec3 n = normalize(v_nrm.xyz);
    vec3 v = (cam.xyz - v_pos) / max(dist, 0.001);
    vec4 t = texture2D(tex, v_uv);
#ifdef HIGH
    // Bumps: tangents follow the way box_uv() in gfx.rs lays the texture out.
    vec2 b = (t.rg - 0.5) * 2.0 * surface.z;
    vec3 side = abs(n.y) > 0.9 ? vec3(1.0, 0.0, 0.0) : normalize(vec3(n.z, 0.0, -n.x));
    vec3 up = abs(n.y) > 0.9 ? vec3(0.0, 0.0, 1.0) : vec3(0.0, 1.0, 0.0);
    vec3 bumped = normalize(n + side * b.x + up * b.y);
#else
    vec3 bumped = n;
#endif
    vec3 base = v_col.rgb * t.b * 2.0;
    float gloss = surface.x * t.a;

    // Rain left puddles: dark, smooth and very shiny.
    float puddle = 0.0;
#ifndef MIRROR
    if (surface.w > 0.0 && n.y > 0.9) {
        puddle = smoothstep(0.50, 0.62, texture2D(tex, v_pos.xz * 0.021).a) * surface.w;
        base *= 1.0 - 0.45 * puddle;
        bumped = normalize(mix(bumped, n, puddle));
        gloss = mix(gloss, 1.0, puddle);
    }
#endif

    // Sky from above, bounce from below, the moon, then every nearby lamp and sign.
    vec3 light = mix(vec3(0.36, 0.30, 0.42), vec3(0.52, 0.50, 0.62), n.y * 0.5 + 0.5);
    light += vec3(0.30, 0.31, 0.36) * max(dot(bumped, MOON), 0.0) * (1.0 - fog.w * 0.6);
    light += vec3(0.16) * fog.w;
    vec3 shine = vec3(0.0);
    float tight = mix(12.0, 90.0, gloss);
    for (int i = 0; i < LIGHTS; i++) {
        vec3 d = lights[i].xyz - v_pos;
        float reach = lights[i].w;
        float k = max(0.0, 1.0 - dot(d, d) / (reach * reach));
        if (k > 0.0) {
            d = normalize(d);
            k *= k;
            light += tints[i].rgb * k * (0.25 + 0.75 * max(dot(bumped, d), 0.0));
#ifndef MIRROR
            shine += tints[i].rgb * k * pow(max(dot(bumped, normalize(d + v)), 0.0), tight) * gloss;
#endif
        }
    }
    vec3 c = base * light + shine * 0.9;

#ifndef MIRROR
    float graze = pow(1.0 - max(dot(bumped, v), 0.0), 4.0);
    vec3 r = reflect(-v, bumped);
    if (surface.y > 0.0 && n.y > 0.9 && v_pos.y < 0.2) {
        // Floors and roads really mirror the scene.
        float k = surface.y * mix(0.35, 1.0, puddle) * mix(0.35, 1.0, graze);
#ifdef HIGH
        vec2 at = gl_FragCoord.xy * screen.xy + bumped.xz * vec2(0.10, 0.10);
        float smear = mix(0.030, 0.004, max(puddle, gloss * 0.5));
        vec3 m = texture2D(mirror, at).rgb * 0.34;
        m += texture2D(mirror, at + vec2(0.0, smear)).rgb * 0.22;
        m += texture2D(mirror, at - vec2(0.0, smear)).rgb * 0.22;
        m += texture2D(mirror, at + vec2(smear * 0.3, smear * 2.0)).rgb * 0.11;
        m += texture2D(mirror, at - vec2(smear * 0.3, smear * 2.0)).rgb * 0.11;
        c = mix(c, m * 1.15, k);
#else
        c += surroundings(r) * k * 0.5;
#endif
    } else {
        c += surroundings(r) * gloss * mix(0.22, 0.9, graze);
    }
#endif
    gl_FragColor = vec4(mix(c, fog.rgb, haze), 0.0);
}
