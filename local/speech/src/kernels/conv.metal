struct Conv {
    uint rows;
    uint inputs;
    uint outputs;
    uint width;
    uint dilation;
};

constant uint BANDS = 4;
constant uint TILES = 2;

kernel void conv(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                 device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                 constant Conv &p [[buffer(4)]], uint2 group [[threadgroup_position_in_grid]],
                 uint lane [[thread_index_in_simdgroup]]) {
    uint inputs = wide(p.inputs), outputs = wide(p.outputs);
    uint row = group.y * BANDS * 8, column = group.x * TILES * 8;
    uint tiles = min(TILES, (outputs - column) / 8);
    simdgroup_float8x8 sums[BANDS][TILES];
    for (uint band = 0; band < BANDS; band++)
        for (uint tile = 0; tile < TILES; tile++)
            sums[band][tile] = make_filled_simdgroup_matrix<float, 8>(0.0f);
    for (uint tap = 0; tap < p.width; tap++) {
        device const float *from = x + (row + tap * p.dilation) * inputs;
        device const float *by = w + tap * inputs * outputs + column;
        for (uint i = 0; i < inputs; i += 8) {
            simdgroup_float8x8 seen[BANDS];
            for (uint band = 0; band < BANDS; band++)
                simdgroup_load(seen[band], from + band * 8 * inputs + i, inputs);
            for (uint tile = 0; tile < TILES; tile++) {
                if (tile >= tiles) break;
                simdgroup_float8x8 weight;
                simdgroup_load(weight, by + i * outputs + tile * 8, outputs);
                for (uint band = 0; band < BANDS; band++)
                    simdgroup_multiply_accumulate(sums[band][tile], seen[band], weight,
                                                  sums[band][tile]);
            }
        }
    }
    for (uint band = 0; band < BANDS; band++)
        for (uint tile = 0; tile < tiles; tile++)
            simdgroup_store(sums[band][tile], y + (row + band * 8) * outputs + column + tile * 8,
                            outputs);
    simdgroup_barrier(mem_flags::mem_device);
    uint across = tiles * 8;
    for (uint at = lane; at < BANDS * 8 * across; at += LANES)
        y[(row + at / across) * outputs + column + at % across] += b[column + at % across];
}

struct Strided {
    uint rows;
    uint inputs;
    uint outputs;
    uint width;
    uint stride;
    uint padding;
    uint from_rows;
};

kernel void conv_strided(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                         device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                         constant Strided &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint inputs = wide(p.inputs), outputs = wide(p.outputs);
    if (at.y >= p.rows || at.x >= outputs) return;
    float sum = b[at.x];
    for (uint tap = 0; tap < p.width; tap++) {
        int row = int(at.y * p.stride + tap) - int(p.padding);
        if (row < 0 || row >= int(p.from_rows)) continue;
        for (uint i = 0; i < p.inputs; i++)
            sum += x[row * inputs + i] * w[(tap * inputs + i) * outputs + at.x];
    }
    y[at.y * outputs + at.x] = sum;
}

kernel void conv_spread(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                        device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                        constant Strided &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint inputs = wide(p.inputs), outputs = wide(p.outputs);
    if (at.y >= p.rows || at.x >= outputs) return;
    float sum = b[at.x];
    uint place = at.y + p.padding;
    for (uint tap = place % p.stride; tap < p.width && tap <= place; tap += p.stride) {
        uint row = (place - tap) / p.stride;
        if (row >= p.from_rows) continue;
        device const float4 *from = (device const float4 *)(x + row * inputs);
        device const float4 *by = (device const float4 *)(w + (tap * outputs + at.x) * inputs);
        for (uint i = 0; i < inputs / 4; i++) sum += dot(from[i], by[i]);
    }
    y[at.y * outputs + at.x] = sum;
}

kernel void conv_each(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                      device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                      constant Strided &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.inputs);
    if (at.y >= p.rows || at.x >= columns) return;
    float sum = b[at.x];
    uint place = at.y + p.padding;
    for (uint tap = place % p.stride; tap < p.width && tap <= place; tap += p.stride) {
        uint row = (place - tap) / p.stride;
        if (row < p.from_rows) sum += x[row * columns + at.x] * w[tap * columns + at.x];
    }
    y[at.y * columns + at.x] = sum;
}
