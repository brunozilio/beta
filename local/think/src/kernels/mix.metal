constant uint WIDTH = 2048;
constant uint STREAMS = 4;

inline float4 group_sum4(float4 value, threadgroup float4* room, uint lane, uint group, uint groups) {
    float4 part = simd_sum(value);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (lane == 0) {
        room[group] = part;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float4 total = 0.0f;
    for (uint i = 0; i < groups; i++) {
        total += room[i];
    }
    return total;
}

kernel void mix_norm(device float* x [[buffer(0)]], device const float* norm [[buffer(1)]],
                     device const float* inject [[buffer(2)]], device float* y [[buffer(3)]],
                     device float* weights [[buffer(4)]], device const float* branch [[buffer(5)]],
                     device float* partials [[buffer(6)]], device atomic_uint* counters [[buffer(7)]],
                     constant uint* v [[buffer(8)]], uint2 at [[threadgroup_position_in_grid]],
                     uint t [[thread_index_in_threadgroup]], uint lane [[thread_index_in_simdgroup]],
                     uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8];
    threadgroup float4 rooms[8];
    threadgroup uint arrival;
    uint s = at.x;
    uint row = at.y;
    uint wide = WIDTH * STREAMS;
    device float* xr = x + ulong(row) * wide + s * WIDTH;
    float value[8];
    for (uint i = 0; i < 8; i++) {
        value[i] = xr[t + i * 256];
    }
    if (v[1] != 0) {
        float w = weights[row * STREAMS + s];
        for (uint i = 0; i < 8; i++) {
            value[i] += branch[row * WIDTH + t + i * 256] * w;
            xr[t + i * 256] = value[i];
        }
    }
    float squares = 0.0f;
    for (uint i = 0; i < 8; i++) {
        squares += value[i] * value[i];
    }
    float scale = rsqrt(group_sum(squares, room, lane, group, 8) / float(WIDTH) + 1e-6f);
    float4 dots = 0.0f;
    for (uint i = 0; i < 8; i++) {
        uint c = s * WIDTH + t + i * 256;
        float scaled = value[i] * scale * norm[c];
        y[ulong(row) * wide + c] = bf(scaled);
        for (uint j = 0; j < STREAMS && v[0] != 0; j++) {
            dots[j] += inject[j * wide + c] * scaled;
        }
    }
    if (v[0] == 0) {
        return;
    }
    float4 part = group_sum4(dots, rooms, lane, group, 8);
    device float* parts = partials + ulong(row) * STREAMS * STREAMS;
    if (t < STREAMS) {
        parts[s * STREAMS + t] = part[t];
    }
    if (!arrive_last(counters + row, STREAMS, t, &arrival)) {
        return;
    }
    if (t < STREAMS) {
        float total = 0.0f;
        for (uint k = 0; k < STREAMS; k++) {
            total += k == s ? part[t] : parts[k * STREAMS + t];
        }
        weights[row * STREAMS + t] = 2.0f * sig(total / 4.0f);
    }
    if (t == 0) {
        atomic_store_explicit(counters + row, 0u, memory_order_relaxed);
    }
}

kernel void mix_up(device const uchar* weights [[buffer(0)]], device const float* low [[buffer(1)]],
                   device const float* y [[buffer(2)]], device float* h [[buffer(3)]],
                   constant uint* v [[buffer(4)]], uint at [[threadgroup_position_in_grid]],
                   uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    uint d = at * 8 + group;
    uint s = lane / 8;
    uint c = lane % 8;
    float w[32];
    chunk(weights + ulong(s * WIDTH + d) * v[2], v[1], c, 256, w);
    for (uint row = 0; row < v[0]; row++) {
        device const float* xr = low + row * 256 + c * 32;
        float part = 0.0f;
        for (uint l = 0; l < 32; l++) {
            part = fma(w[l], xr[l], part);
        }
        part += simd_shuffle_xor(part, 4);
        part += simd_shuffle_xor(part, 2);
        part += simd_shuffle_xor(part, 1);
        uint c_ = row * WIDTH * STREAMS + s * WIDTH + d;
        float mine = y[c_] * sig(bf(part));
        float sum = simd_shuffle(mine, 0);
        sum += simd_shuffle(mine, 8);
        sum += simd_shuffle(mine, 16);
        sum += simd_shuffle(mine, 24);
        if (lane == 0) {
            h[row * WIDTH + d] = bf(sum / 4.0f);
        }
    }
}

kernel void mix_out(device const float* y [[buffer(0)]], device const float* g [[buffer(1)]],
                    device float* h [[buffer(2)]], constant uint* v [[buffer(3)]],
                    uint2 at [[thread_position_in_grid]]) {
    uint d = at.x;
    uint row = at.y;
    if (d >= WIDTH || row >= v[0]) {
        return;
    }
    float sum = 0.0f;
    for (uint s = 0; s < STREAMS; s++) {
        ulong c = ulong(row) * WIDTH * STREAMS + s * WIDTH + d;
        sum += y[c] * sig(g[c]);
    }
    h[row * WIDTH + d] = bf(sum / 4.0f);
}

kernel void combine(device float* x [[buffer(0)]], device const float* branch [[buffer(1)]],
                    device const float* weights [[buffer(2)]], constant uint* v [[buffer(3)]],
                    uint2 at [[thread_position_in_grid]]) {
    uint d = at.x;
    uint row = at.y;
    if (d >= WIDTH || row >= v[0]) {
        return;
    }
    float b = branch[row * WIDTH + d];
    for (uint s = 0; s < STREAMS; s++) {
        x[row * WIDTH * STREAMS + s * WIDTH + d] += b * weights[row * STREAMS + s];
    }
}
