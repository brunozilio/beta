constant uint WIDTH = 2048;
constant uint STREAMS = 4;

inline float4 group_sum4(float4 value, threadgroup float4* room, uint lane, uint group) {
    float4 part = simd_sum(value);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (lane == 0) {
        room[group] = part;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float4 total = 0.0f;
    for (uint i = 0; i < 16; i++) {
        total += room[i];
    }
    return total;
}

kernel void mix_norm(device float4* x [[buffer(0)]], device const float4* norm [[buffer(1)]],
                     device const float4* inject [[buffer(2)]], device float4* y [[buffer(3)]],
                     device float* weights [[buffer(4)]], device const float4* branch [[buffer(5)]],
                     constant uint* v [[buffer(6)]],
                     uint row [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                     uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float4 room[16];
    uint quarter = WIDTH / 4;
    device float4* xr = x + row * quarter * STREAMS;
    float4 value[STREAMS];
    float4 squares = 0.0f;
    for (uint s = 0; s < STREAMS; s++) {
        value[s] = xr[s * quarter + t];
    }
    if (v[1] != 0) {
        float4 b = branch[row * quarter + t];
        for (uint s = 0; s < STREAMS; s++) {
            value[s] += b * weights[row * STREAMS + s];
            xr[s * quarter + t] = value[s];
        }
    }
    for (uint s = 0; s < STREAMS; s++) {
        squares[s] = dot(value[s], value[s]);
    }
    float4 scale = rsqrt(group_sum4(squares, room, lane, group) / float(WIDTH) + 1e-6f);
    float4 dots = 0.0f;
    for (uint s = 0; s < STREAMS; s++) {
        uint c = s * quarter + t;
        float4 scaled = value[s] * scale[s] * norm[c];
        y[row * quarter * STREAMS + c] = float4(bf(scaled.x), bf(scaled.y), bf(scaled.z), bf(scaled.w));
        for (uint j = 0; j < STREAMS && v[0] != 0; j++) {
            dots[j] += dot(inject[j * quarter * STREAMS + c], scaled);
        }
    }
    if (v[0] == 0) {
        return;
    }
    float4 total = group_sum4(dots, room, lane, group);
    if (t < STREAMS) {
        weights[row * STREAMS + t] = 2.0f * sig(total[t] / 4.0f);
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
