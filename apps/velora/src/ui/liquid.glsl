// Liquid glass, ported from rust-glass's glass.wgsl (MIT, Copyright (c) 2026
// Mohammad Amara): the surface is flat in the middle and curves down near its
// outline, so pixels near the edge show the backdrop from further inside.
// Left out: groups of shapes, pinch, magnification and the press light.
precision highp float;

uniform sampler2D u_backdrop;
uniform vec2 u_screen;    // the window, in pixels
uniform vec4 u_map;       // backdrop uv = pixel * xy + zw
uniform vec4 u_rect;      // the glass, in pixels from the top left
uniform float u_ppp;
uniform float u_radius;
uniform float u_opacity;
uniform float u_dark;     // 1 dark glass, 0 light glass
uniform float u_blur;
uniform vec2 u_bend;      // refraction, depth of the curved edge
uniform vec2 u_range;     // the backdrop's brightness is mapped to this
uniform vec4 u_tint;
uniform vec2 u_shadow;    // strength, radius
uniform float u_pass;     // 1: only the edge, over what is on the glass; 2: the glass's outline
uniform float u_linear;   // the backdrop is read as linear light
uniform float u_rim;      // how bright the outline is
uniform float u_clear;    // over the see-through window

out vec4 o_color;

const vec2 LIGHT = vec2(-0.5, -0.866);
const float OUTER = 3.0;
const float OUTER_DEPTH = 4.0;
const float DISPERSION = 0.10;
const float SATURATION = 1.5;

float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
vec3 vibrance(vec3 c, float s) { return max(mix(vec3(luma(c)), c, s), vec3(0.0)); }
float gauss(float x) { return exp(-x * x); }

// Distance to a continuous (superellipse) corner, and the outward normal.
vec3 squircle(vec2 p, vec2 h, float radius) {
    const float n = 2.83;
    vec2 r = vec2(max(min(radius * 1.35, min(h.x, h.y)), 0.001));
    vec2 s = vec2(p.x >= 0.0 ? 1.0 : -1.0, p.y >= 0.0 ? 1.0 : -1.0);
    vec2 q = abs(p) - (h - r);
    if (q.x > 0.0 && q.y > 0.0) {
        vec2 u = q / r;
        float l = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        vec2 g = vec2(pow(u.x, n - 1.0), pow(u.y, n - 1.0)) * pow(l, 1.0 - n) / r;
        float gl = max(length(g), 1e-5);
        return vec3((l - 1.0) / gl, s * g / gl);
    }
    vec2 e = q - r;
    return e.x > e.y ? vec3(e.x, s.x, 0.0) : vec3(e.y, 0.0, s.y);
}

// A quarter circle bevel: 1 at the rim, falling to 0 where the curve ends.
float bevel(float t) {
    float u = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(max(1.0 - u * u, 0.0));
}

float lens(float depth) {
    return OUTER * u_ppp * bevel(depth / (OUTER_DEPTH * u_ppp)) - u_bend.x * bevel(depth / u_bend.y);
}

vec3 bicubic(vec2 uv, float lod) {
    vec2 dim = vec2(textureSize(u_backdrop, int(lod)));
    vec2 x = uv * dim - 0.5;
    vec2 f = fract(x);
    vec2 i = floor(x);
    vec2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    vec2 w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    vec2 w3 = f * f * f / 6.0;
    vec2 w2 = 1.0 - w0 - w1 - w3;
    vec2 g0 = w0 + w1;
    vec2 g1 = w2 + w3;
    vec2 h0 = (i - 0.5 + w1 / g0) / dim;
    vec2 h1 = (i + 1.5 + w3 / g1) / dim;
    // (+0.5: the painter's mipmapped textures lean half a level sharper.)
    vec3 a = textureLod(u_backdrop, h0, lod + 0.5).rgb;
    vec3 b = textureLod(u_backdrop, vec2(h1.x, h0.y), lod + 0.5).rgb;
    vec3 c = textureLod(u_backdrop, vec2(h0.x, h1.y), lod + 0.5).rgb;
    vec3 d = textureLod(u_backdrop, h1, lod + 0.5).rgb;
    return mix(mix(d, c, g0.x), mix(b, a, g0.x), g0.y);
}

vec3 gamma(vec3 c) {
    if (u_linear < 0.5) return c;
    return mix(1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, c * 12.92, vec3(lessThan(c, vec3(0.0031308))));
}

// The backdrop at pixel `p`, blurred over about `r` pixels.
vec3 backdrop(vec2 p, float r) {
    vec2 uv = clamp(p, vec2(0.5), u_screen - 0.5) * u_map.xy + u_map.zw;
    float texels = abs(u_map.x) * float(textureSize(u_backdrop, 0).x);
    float lod = clamp(log2(1.0 + r * texels * 0.75), 0.0, 6.0);
    float l0 = floor(lod);
    return gamma(mix(bicubic(uv, l0), bicubic(uv, l0 + 1.0), lod - l0));
}

void main() {
    vec2 p = vec2(gl_FragCoord.x, u_screen.y - gl_FragCoord.y);
    vec2 mid = (u_rect.xy + u_rect.zw) * 0.5;
    vec2 h = (u_rect.zw - u_rect.xy) * 0.5;
    vec3 f = squircle(p - mid, h, u_radius);
    float d = f.x;
    vec2 n = f.yz;
    float cov = smoothstep(0.72, -0.72, d);

    float ds = squircle(p - mid - vec2(0.0, u_shadow.y * 0.35), h, u_radius).x;
    float under = u_shadow.x / (1.0 + exp(ds / (u_shadow.y * 0.38)));
    if (u_pass > 1.5) {
        o_color = vec4(0.0, 0.0, 0.0, cov * u_opacity);
        return;
    }
    if (u_pass > 0.5) {
        // The corners outside the glass show the picture again.
        vec2 inside = step(u_rect.xy, p) * step(p, u_rect.zw);
        if (inside.x * inside.y < 0.5 || d < -4.0 * u_ppp) discard;
        vec2 uv = p * u_map.xy + u_map.zw;
        float out_a = 1.0 - cov;
        float bright = 0.30 + 0.70 * min(0.8 * pow(max(dot(n, LIGHT), 0.0), 1.6) + pow(max(-dot(n, LIGHT), 0.0), 1.2), 1.0);
        float w = max(0.8 * u_ppp, 0.9);
        float a = u_rim * bright * gauss((-d - w * 0.55) / (w * 0.68)) * cov;
        vec3 behind = u_clear > 0.5 ? vec3(0.0) : gamma(texture(u_backdrop, uv).rgb);
        o_color = vec4(behind * out_a + vec3(a), out_a + a * (1.0 - u_clear));
        return;
    }
    if (cov <= 0.0) {
        o_color = vec4(0.0, 0.0, 0.0, under * u_opacity);
        return;
    }

    float depth = max(-d, 0.0);
    // How much is there: the window behind shows through the rest.
    float body = 1.0;
    float facing = dot(n, LIGHT);
    float near = max(facing, 0.0);
    float far = max(-facing, 0.0);

    // The lens. Colours separate the other way where light leaves the glass.
    float shift = lens(depth);
    float spread = DISPERSION * mix(1.0, -0.55, smoothstep(0.0, 0.5, far));
    float blur = u_blur * mix(0.35, 1.0, smoothstep(0.0, u_bend.y, depth));
    bool seen = u_map.x != 0.0;
    vec3 c = seen ? backdrop(p + n * shift, blur) : vec3(0.0);
    if (seen && abs(shift) > 1.0) {
        c.r = backdrop(p + n * shift * (1.0 + spread), blur).r;
        c.b = backdrop(p + n * shift * (1.0 - spread), blur).b;
    }

    c = vibrance(c, SATURATION);
    if (u_clear > 0.5) {
        float there = seen ? textureLod(u_backdrop, clamp(p, vec2(0.5), u_screen - 0.5) * u_map.xy + u_map.zw, 4.0).a : 0.0;
        body = there * (1.0 - u_tint.a) + u_tint.a;
        c = min(c, vec3(1.0)) * u_range.y * (1.0 - u_tint.a) + u_tint.rgb * u_tint.a;
    } else {
        c = u_range.x + min(c, vec3(1.0)) * (u_range.y - u_range.x);
        c = mix(c, u_tint.rgb, u_tint.a);
    }

    // A soft shade towards the light, the light it focused on the far side.
    float half_min = min(h.x, h.y);
    float e = 1.0 - smoothstep(0.0, min(half_min * 0.95, 34.0 * u_ppp), depth);
    c *= 1.0 - 0.05 * e * e * near;
    float glow = 0.10 * e * e * far + 0.05 * u_clear * e * e * near;
    c = mix(c, vec3(1.0), glow);
    body = mix(body, 1.0, glow);

    // A thin dark line inside the outline, then the bright rim on top.
    float edge = gauss(max(depth - 0.18 * u_ppp, 0.0) / max(0.40 * u_ppp, 0.7));
    c = mix(c, c * 0.45, 0.22 * edge * step(0.01, u_rim) * (1.0 - 0.92 * smoothstep(0.1, 0.8, far)));
    float rw = max(0.8 * u_ppp, 0.9);
    float line = gauss((-d - rw * 0.55) / (rw * 0.68));
    float soft = exp(-depth / (rw * 3.2));
    float profile = 0.75 * line + 0.25 * soft * (1.0 - 0.5 * u_dark);
    float dir = 0.8 * pow(near, 1.6) + pow(far, 1.2);
    float rim = clamp((0.30 + 0.70 * min(dir, 1.0)) * profile * u_rim, 0.0, 1.0);
    c = mix(c, mix(vec3(1.0), min(vibrance(c, 1.4) * 1.5 + 0.15, vec3(1.0)), 0.25 * (1.0 - u_clear)), rim * mix(1.0, 0.8, u_clear));
    body = mix(body, 1.0, rim * 0.8);

    o_color = (vec4(clamp(c, 0.0, 1.0) * cov, body * cov) + vec4(0.0, 0.0, 0.0, under) * (1.0 - cov)) * u_opacity;
}
