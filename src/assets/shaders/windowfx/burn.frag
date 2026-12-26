in vec2 v_p;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    vec2 uv = (v_p - u_window.xy) / u_window.zw;
    if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0))))
        discard;
    float m = 1.0 - u_progress;
    vec2 q = uv * vec2(u_window.z / u_window.w, 1.0);
    float n = noise(q * 7.0) * 0.6 + noise(q * 19.0) * 0.3 + noise(q * 53.0) * 0.1;
    float edge = (1.0 - uv.y) * 0.7 + n * 0.3 - (m * 1.2 - 0.14);
    if (edge < 0.0)
        discard;
    float on = smoothstep(0.0, 0.05, m);
    vec4 c = texture(u_tex, lk_texuv(uv));
    float scorch = (1.0 - smoothstep(0.02, 0.14, edge)) * on;
    c.rgb *= 1.0 - 0.85 * scorch;
    float ember = (1.0 - smoothstep(0.0, 0.035, edge)) * on;
    float flicker = 0.75 + 0.25 * noise(q * 40.0 + u_time * 12.0);
    vec3 fire = mix(vec3(1.0, 0.25, 0.02), vec3(1.0, 0.85, 0.35), ember * flicker);
    fragColor = mix(c, vec4(fire, 1.0), ember * flicker);
}
