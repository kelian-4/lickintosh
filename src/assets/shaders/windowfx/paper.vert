out vec2 v_uv;
out vec3 v_pos;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y) - 0.5;
}

void main() {
    float m = 1.0 - u_progress;
    vec2 size = u_window.zw;
    float radius = 0.2 * min(size.x, size.y);
    float crumple = smoothstep(0.0, 0.68, m);
    float fall = clamp((m - 0.66) / 0.34, 0.0, 1.0);
    vec2 d = (a_uv - 0.5) * size;
    vec2 ball = vec2(noise(a_uv * 6.0), noise(a_uv * 6.0 + 31.0)) * radius * 2.2 + (a_uv - 0.5) * radius * 0.6;
    vec2 pos = mix(d, ball, crumple);
    pos += vec2(noise(a_uv * 4.0 + 7.0), noise(a_uv * 4.0 + 19.0)) * min(size.x, size.y) * 0.3 * sin(crumple * 3.14159);
    float z = (noise(a_uv * 7.0 + 3.0) + noise(a_uv * 13.0) * 0.5) * radius * 1.6 * crumple;
    float angle = fall * 2.5;
    pos = mat2(cos(angle), sin(angle), -sin(angle), cos(angle)) * pos;
    vec2 center = u_window.xy + size * 0.5 + vec2(fall * size.x * 0.12, fall * fall * size.y * 0.9);
    v_uv = a_uv;
    v_pos = vec3(pos, z);
    gl_Position = lk_clip(center + pos);
}
