struct Plane {
    uint times;
    uint bands;
    uint channels;
    uint out_times;
    uint out_bands;
};

kernel void plane_first(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                        device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                        constant Plane &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint channels = wide(p.channels);
    if (at.y >= p.out_times * p.out_bands || at.x >= channels) return;
    uint time = at.y / p.out_bands, band = at.y % p.out_bands;
    float sum = at.x < p.channels ? b[at.x] : 0.0f;
    for (uint i = 0; i < 3 && at.x < p.channels; i++) {
        int row = int(time * 2 + i) - 1;
        if (row < 0 || row >= int(p.times)) continue;
        for (uint j = 0; j < 3; j++) {
            int column = int(band * 2 + j) - 1;
            if (column < 0 || column >= int(p.bands)) continue;
            sum += x[row * wide(p.bands) + column] * w[at.x * 9 + i * 3 + j];
        }
    }
    y[at.y * channels + at.x] = max(sum, 0.0f);
}

kernel void plane_each(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                       device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                       constant Plane &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint channels = wide(p.channels);
    if (at.y >= p.out_times * p.out_bands || at.x >= channels) return;
    uint time = at.y / p.out_bands, band = at.y % p.out_bands;
    float sum = at.x < p.channels ? b[at.x] : 0.0f;
    for (uint i = 0; i < 3 && at.x < p.channels; i++) {
        int row = int(time * 2 + i) - 1;
        if (row < 0 || row >= int(p.times)) continue;
        for (uint j = 0; j < 3; j++) {
            int column = int(band * 2 + j) - 1;
            if (column < 0 || column >= int(p.bands)) continue;
            sum += x[(row * p.bands + column) * channels + at.x] * w[at.x * 9 + i * 3 + j];
        }
    }
    y[at.y * channels + at.x] = sum;
}

struct Flat {
    uint times;
    uint bands;
    uint channels;
};

kernel void planes_flat(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                        constant Flat &p [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.channels * p.bands);
    if (at.y >= p.times || at.x >= columns) return;
    if (at.x >= p.channels * p.bands) {
        y[at.y * columns + at.x] = 0.0f;
        return;
    }
    uint channel = at.x / p.bands, band = at.x % p.bands;
    y[at.y * columns + at.x] = x[(at.y * p.bands + band) * wide(p.channels) + channel];
}

struct Depth {
    uint rows;
    uint columns;
    uint width;
};

kernel void depthwise(device const float *x [[buffer(0)]], device const float *w [[buffer(1)]],
                      device const float *b [[buffer(2)]], device float *y [[buffer(3)]],
                      constant Depth &p [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    if (at.y >= p.rows || at.x >= columns) return;
    if (at.x >= p.columns) {
        y[at.y * columns + at.x] = 0.0f;
        return;
    }
    float sum = b[at.x];
    int reach = int(p.width / 2);
    for (uint tap = 0; tap < p.width; tap++) {
        int row = int(at.y) + int(tap) - reach;
        if (row < 0 || row >= int(p.rows)) continue;
        sum += x[row * columns + at.x] * w[at.x * p.width + tap];
    }
    y[at.y * columns + at.x] = sum / (1.0f + exp(-sum));
}

struct Gate {
    uint rows;
    uint columns;
};

kernel void glu(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                constant Gate &p [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns), from = wide(2 * p.columns);
    if (at.y >= p.rows || at.x >= columns) return;
    if (at.x >= p.columns) {
        y[at.y * columns + at.x] = 0.0f;
        return;
    }
    float value = x[at.y * from + at.x], gate = x[at.y * from + p.columns + at.x];
    y[at.y * columns + at.x] = value / (1.0f + exp(-gate));
}

constant uint MOST_SCORES = 16;

kernel void relative(device const float *q [[buffer(0)]], device const float *k [[buffer(1)]],
                     device const float *v [[buffer(2)]], device const float *places [[buffer(3)]],
                     device const float *first [[buffer(4)]],
                     device const float *second [[buffer(5)]], device float *y [[buffer(6)]],
                     constant Attention &p [[buffer(7)]],
                     uint2 group [[threadgroup_position_in_grid]],
                     uint lane [[thread_index_in_simdgroup]]) {
    if (group.y >= p.rows || group.x >= p.heads) return;
    uint size = p.columns / p.heads, start = group.x * size;
    device const float4 *asked = (device const float4 *)(q + group.y * p.columns + start);
    device const float4 *content = (device const float4 *)(first + start);
    device const float4 *position = (device const float4 *)(second + start);
    float scores[MOST_SCORES];
    float top = -INFINITY, scale = rsqrt(float(size));
    for (uint i = 0, row = lane; row < p.rows; i++, row += LANES) {
        device const float4 *key = (device const float4 *)(k + row * p.columns + start);
        uint place = p.rows - 1 - group.y + row;
        device const float4 *far = (device const float4 *)(places + place * p.columns + start);
        float sum = 0;
        for (uint j = 0; j < size / 4; j++)
            sum += dot(asked[j] + content[j], key[j]) + dot(asked[j] + position[j], far[j]);
        scores[i] = sum * scale;
        top = max(top, scores[i]);
    }
    top = simd_max(top);
    float total = 0;
    float4 found[MOST_SCORES * 2] = {};
    for (uint i = 0, row = lane; row < p.rows; i++, row += LANES) {
        float weight = exp(scores[i] - top);
        total += weight;
        device const float4 *value = (device const float4 *)(v + row * p.columns + start);
        for (uint j = 0; j < size / 4; j++) found[j] += weight * value[j];
    }
    total = simd_sum(total);
    device float4 *to = (device float4 *)(y + group.y * p.columns + start);
    for (uint j = 0; j < size / 4; j++) {
        float4 sum = simd_sum(found[j]) / total;
        if (lane == 0) to[j] = sum;
    }
}
