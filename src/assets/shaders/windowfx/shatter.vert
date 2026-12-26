out vec2 v_uv;
out vec2 v_cell;
out vec2 v_side;
out float v_fade;
out float v_turn;

const vec2 N = vec2(8.0, 6.0);

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

vec2 corner(vec2 g) {
    vec2 j = (vec2(hash(g), hash(g + 17.3)) - 0.5) * 0.75;
    j *= vec2(greaterThan(g, vec2(0.0))) * vec2(lessThan(g, N));
    return (g + j) / N;
}

void main() {
    vec2 index = floor(a_uv * (2.0 * N - 1.0) + 0.5);
    vec2 cell = floor(index / 2.0);
    vec2 side = index - cell * 2.0;
    vec2 size = u_window.zw;
    vec2 uv = corner(cell + side);
    vec2 mid = (corner(cell) + corner(cell + vec2(1, 0)) + corner(cell + vec2(0, 1)) + corner(cell + 1.0)) * 0.25;
    float m = 1.0 - u_progress;
    float t = clamp(m * 1.45 - length(mid - 0.5) * 0.4 - hash(cell) * 0.1, 0.0, 1.0);
    vec2 offset = vec2((mid.x - 0.5) * size.x * 0.5 * t, t * t * size.y * (0.9 + hash(cell + 3.1)) - t * size.y * 0.12);
    float angle = (hash(cell + 9.7) - 0.5) * 4.0 * t;
    vec2 r = mat2(cos(angle), sin(angle), -sin(angle), cos(angle)) * ((uv - mid) * size);
    v_uv = uv;
    v_cell = cell;
    v_side = side;
    v_fade = 1.0 - smoothstep(0.65, 1.0, t);
    v_turn = 1.0 + 0.3 * sin(angle * 3.0);
    gl_Position = lk_clip(u_window.xy + mid * size + r + offset);
}
