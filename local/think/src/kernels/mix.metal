constant uint WIDTH = 2048;
constant uint STREAMS = 4;

kernel void mix_norm(device float* x [[buffer(0)]], device const float* norm [[buffer(1)]],
                     device const float* inject [[buffer(2)]], device float* y [[buffer(3)]],
                     device float* weights [[buffer(4)]], device const float* branch [[buffer(5)]],
                     constant uint* v [[buffer(6)]],
                     uint row [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                     uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8];
    device float* xr = x + row * WIDTH * STREAMS;
    if (v[1] != 0) {
        float w[STREAMS];
        for (uint s = 0; s < STREAMS; s++) {
            w[s] = weights[row * STREAMS + s];
        }
        for (uint d = t; d < WIDTH; d += 256) {
            float b = branch[row * WIDTH + d];
            for (uint s = 0; s < STREAMS; s++) {
                xr[s * WIDTH + d] += b * w[s];
            }
        }
        threadgroup_barrier(mem_flags::mem_device);
    }
    float scale[STREAMS];
    for (uint s = 0; s < STREAMS; s++) {
        float part = 0.0f;
        for (uint d = t; d < WIDTH; d += 256) {
            float value = xr[s * WIDTH + d];
            part += value * value;
        }
        scale[s] = rsqrt(group_sum(part, room, lane, group, 8) / float(WIDTH) + 1e-6f);
    }
    float dots[STREAMS] = {0, 0, 0, 0};
    for (uint s = 0; s < STREAMS; s++) {
        for (uint d = t; d < WIDTH; d += 256) {
            uint c = s * WIDTH + d;
            float value = xr[c] * scale[s] * norm[c];
            y[row * WIDTH * STREAMS + c] = bf(value);
            for (uint j = 0; j < STREAMS && v[0] != 0; j++) {
                dots[j] += inject[j * WIDTH * STREAMS + c] * value;
            }
        }
    }
    if (v[0] == 0) {
        return;
    }
    for (uint j = 0; j < STREAMS; j++) {
        float total = group_sum(dots[j], room, lane, group, 8);
        if (t == 0) {
            weights[row * STREAMS + j] = 2.0f * sig(total / 4.0f);
        }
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
