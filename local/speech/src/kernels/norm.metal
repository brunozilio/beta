struct Layer {
    uint rows;
    uint columns;
    float least;
};

kernel void layer_norm(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                       device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                       constant Layer &p [[buffer(4)]], uint row [[threadgroup_position_in_grid]],
                       uint lane [[thread_index_in_simdgroup]]) {
    if (row >= p.rows) return;
    uint columns = wide(p.columns);
    device const float *from = x + row * columns;
    device float *to = y + row * columns;
    float sum = 0;
    for (uint i = lane; i < p.columns; i += LANES) sum += from[i];
    float mean = simd_sum(sum) / p.columns;
    float spread = 0;
    for (uint i = lane; i < p.columns; i += LANES) spread += (from[i] - mean) * (from[i] - mean);
    float scale = rsqrt(simd_sum(spread) / p.columns + p.least);
    for (uint i = lane; i < columns; i += LANES)
        to[i] = i < p.columns ? (from[i] - mean) * scale * w[i] + b[i] : 0.0f;
}

constant uint BLOCK = 256;

struct Styled {
    uint rows;
    uint columns;
    uint snake;
};

kernel void measure_blocks(device const float *x [[buffer(0)]], device float *stats [[buffer(1)]],
                           constant Styled &p [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    uint start = at.y * BLOCK;
    if (start >= p.rows || at.x >= columns) return;
    uint count = min(BLOCK, p.rows - start);
    device const float *from = x + start * columns + at.x;
    float sum = 0;
    for (uint i = 0; i < count; i++) sum += from[i * columns];
    float mean = sum / count, spread = 0;
    for (uint i = 0; i < count; i++) {
        float away = from[i * columns] - mean;
        spread += away * away;
    }
    stats[(at.y * columns + at.x) * 2] = mean;
    stats[(at.y * columns + at.x) * 2 + 1] = spread;
}

kernel void measure_columns(device const float *stats [[buffer(0)]],
                            device float *whole [[buffer(1)]], constant Styled &p [[buffer(2)]],
                            uint at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    if (at >= columns) return;
    uint blocks = (p.rows + BLOCK - 1) / BLOCK;
    float mean = 0, spread = 0;
    for (uint i = 0; i < blocks; i++)
        mean += stats[(i * columns + at) * 2] * min(BLOCK, p.rows - i * BLOCK);
    mean /= p.rows;
    for (uint i = 0; i < blocks; i++) {
        float away = stats[(i * columns + at) * 2] - mean;
        spread += stats[(i * columns + at) * 2 + 1] + away * away * min(BLOCK, p.rows - i * BLOCK);
    }
    whole[at * 2] = mean;
    whole[at * 2 + 1] = rsqrt(spread / p.rows + 1e-5f);
}

kernel void apply_style(device const float *x [[buffer(0)]], device const float *whole [[buffer(1)]],
                        device const float *style [[buffer(2)]], device float *y [[buffer(3)]],
                        constant Styled &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    if (at.y >= p.rows || at.x >= columns) return;
    uint i = at.y * columns + at.x;
    if (at.x >= p.columns) {
        y[i] = 0.0f;
        return;
    }
    float v = (x[i] - whole[at.x * 2]) * whole[at.x * 2 + 1];
    v = (1.0f + style[at.x]) * v + style[columns + at.x];
    if (p.snake != 0) {
        float alpha = style[2 * columns + at.x];
        float wave = sin(alpha * v);
        y[i] = v + wave * wave / alpha;
    } else {
        y[i] = v > 0 ? v : v * 0.2f;
    }
}
