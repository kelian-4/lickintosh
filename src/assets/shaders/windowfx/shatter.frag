in vec2 v_uv;
in vec2 v_cell;
in vec2 v_side;
in float v_fade;
in float v_turn;

void main() {
    vec2 between = abs(v_cell - floor(v_cell + 0.5));
    if (max(between.x, between.y) > 0.001)
        discard;
    float m = 1.0 - u_progress;
    vec4 c = texture(u_tex, lk_texuv(v_uv));
    vec2 e = min(v_side, 1.0 - v_side);
    c.rgb += (1.0 - smoothstep(0.0, 0.05, min(e.x, e.y))) * 0.5 * smoothstep(0.0, 0.08, m) * c.a;
    c.rgb *= v_turn;
    fragColor = clamp(c, 0.0, 1.0) * v_fade;
}
