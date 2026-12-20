constant uint CELLS = 256;

struct Attention {
    uint rows;
    uint columns;
    uint heads;
};

kernel void attention(device const float *q [[buffer(0)]], device const float *k [[buffer(1)]],
                      device const float *v [[buffer(2)]], device float *y [[buffer(3)]],
                      constant Attention &p [[buffer(4)]],
                      uint2 group [[threadgroup_position_in_grid]],
                      uint lane [[thread_index_in_simdgroup]]) {
    if (group.y >= p.rows || group.x >= p.heads) return;
    uint size = p.columns / p.heads, start = group.x * size;
    device const float4 *asked = (device const float4 *)(q + group.y * p.columns + start);
    float scores[16];
    float top = -INFINITY, scale = rsqrt(float(size));
    for (uint i = 0, row = lane; row < p.rows; i++, row += LANES) {
        device const float4 *key = (device const float4 *)(k + row * p.columns + start);
        float sum = 0;
        for (uint j = 0; j < size / 4; j++) sum += dot(asked[j], key[j]);
        scores[i] = sum * scale;
        top = max(top, scores[i]);
    }
    top = simd_max(top);
    float total = 0;
    float4 found[16] = {};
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

struct Recurrent {
    uint rows;
};

kernel void lstm(device const float *ahead [[buffer(0)]], device const float *back [[buffer(1)]],
                 device const float *ahead_by [[buffer(2)]],
                 device const float *back_by [[buffer(3)]], device float *y [[buffer(4)]],
                 constant Recurrent &p [[buffer(5)]], uint way [[threadgroup_position_in_grid]],
                 uint unit [[thread_index_in_threadgroup]]) {
    threadgroup float4 states[2][CELLS / 4];
    device const float *entry = way == 0 ? ahead : back;
    device const float *recurrent = way == 0 ? ahead_by : back_by;
    ((threadgroup float *)states[0])[unit] = 0.0f;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float cell = 0;
    for (uint step = 0; step < p.rows; step++) {
        uint row = way == 0 ? step : p.rows - 1 - step;
        threadgroup const float4 *before = states[step & 1];
        float4 gates;
        for (uint gate = 0; gate < 4; gate++) {
            uint line = gate * CELLS + unit;
            device const float4 *by = (device const float4 *)(recurrent + line * CELLS);
            float sum = entry[row * 4 * CELLS + line];
            for (uint i = 0; i < CELLS / 4; i++) sum += dot(by[i], before[i]);
            gates[gate] = clamp(sum, -40.0f, 40.0f);
        }
        float3 open = 1.0f / (1.0f + exp(-gates.xyw));
        cell = cell * open.y + bounded_tanh(gates.z) * open.x;
        float hidden = bounded_tanh(cell) * open.z;
        ((threadgroup float *)states[(step + 1) & 1])[unit] = hidden;
        y[(row * 2 + way) * CELLS + unit] = hidden;
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }
}
