in vec2 v_p;

float box(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p) - half_size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    float m = 1.0 - u_progress;
    vec2 size = u_window.zw;
    vec2 home = u_window.xy + size * 0.5;
    float radius = 0.13 * min(size.x, size.y);
    float melt = smoothstep(0.0, 0.45, m);
    float fall = clamp((m - 0.42) / 0.3, 0.0, 1.0);
    float ground = u_window.y + size.y - radius;
    vec2 center = vec2(home.x, mix(home.y, ground, fall * fall));
    vec2 extent = mix(size * 0.5, vec2(radius), melt);
    extent *= vec2(1.0 - 0.18 * sin(fall * 3.14159), 1.0 + 0.3 * sin(fall * 3.14159));
    vec2 p = v_p - center;
    float wobble = sin(atan(p.y, p.x) * 4.0 + u_time * 16.0) * radius * 0.07 * sin(melt * 3.14159);
    float d = box(p, extent, mix(10.0, min(extent.x, extent.y), melt)) + wobble;
    vec4 color = vec4(0.0);
    if (m < 0.73 && d < 0.5) {
        vec2 n = p / extent;
        vec2 uv = n * 0.5 * (1.0 - 0.25 * melt * dot(n, n)) + 0.5;
        color = texture(u_tex, lk_texuv(clamp(uv, 0.0, 1.0)));
        float rim = smoothstep(-radius * 0.45, 0.0, d) * melt;
        color = mix(color, vec4(0.55, 0.78, 1.0, 1.0), 0.45 * melt * (1.0 - smoothstep(0.0, 1.0, color.a) * 0.5));
        color.rgb += rim * 0.35;
        color += vec4(1.0) * melt * smoothstep(0.28, 0.0, length(n + vec2(0.35, 0.4)));
        color = clamp(color, 0.0, 1.0) * (1.0 - smoothstep(-0.5, 0.5, d));
    }
    float splash = clamp((m - 0.7) / 0.3, 0.0, 1.0);
    if (splash > 0.0) {
        vec2 e = (v_p - vec2(home.x, ground + radius * 0.8)) * vec2(1.0, 3.2);
        for (int i = 0; i < 3; i++) {
            float t = clamp(splash * 1.5 - float(i) * 0.25, 0.0, 1.0);
            float ring = 1.0 - smoothstep(1.5, 6.0, abs(length(e) - radius * (0.5 + t * 4.0)));
            float a = ring * (1.0 - t) * step(0.001, t) * 0.85;
            color += vec4(0.7, 0.87, 1.0, 1.0) * a * (1.0 - color.a);
        }
    }
    fragColor = color;
}
