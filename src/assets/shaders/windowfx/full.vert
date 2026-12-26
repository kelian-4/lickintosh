out vec2 v_p;

void main() {
    v_p = a_uv * u_size;
    gl_Position = lk_clip(v_p);
}
