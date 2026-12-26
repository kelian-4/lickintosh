in vec2 v_uv;
in vec3 v_pos;

void main() {
    float m = 1.0 - u_progress;
    vec4 c = texture(u_tex, lk_texuv(v_uv));
    vec3 n = normalize(cross(dFdx(v_pos), dFdy(v_pos)));
    n *= n.z < 0.0 ? -1.0 : 1.0;
    float folded = smoothstep(0.0, 0.12, m);
    float light = 0.45 + 0.65 * max(dot(n, normalize(vec3(-0.5, -0.6, 0.65))), 0.0);
    c = mix(c, vec4(0.93, 0.92, 0.89, 1.0) * c.a, 0.3 * folded);
    c.rgb = clamp(c.rgb * mix(1.0, light, folded), 0.0, 1.0);
    fragColor = c * (1.0 - smoothstep(0.88, 1.0, m));
}
