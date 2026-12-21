constant uint EXPERTS = 256;
constant uint CHOSEN = 8;
constant uint INNER = 512;
constant uint SLOTS = 9;
constant uint ROUTED = 257;

kernel void route(device const float* logits [[buffer(0)]], device uint* chosen [[buffer(1)]],
                  device float* weights [[buffer(2)]], constant uint* v [[buffer(3)]],
                  uint row [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                  uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float best_value[8];
    threadgroup uint best_index[8];
    threadgroup uint picked[CHOSEN];
    float mine = logits[row * ROUTED + t];
    bool taken = false;
    for (uint r = 0; r < CHOSEN; r++) {
        float value = taken ? -INFINITY : mine;
        float top = simd_max(value);
        uint index = simd_min(value == top && !taken ? t : EXPERTS);
        if (lane == 0) {
            best_value[group] = top;
            best_index[group] = index;
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
        if (t == 0) {
            float most = best_value[0];
            uint at = best_index[0];
            for (uint g = 1; g < 8; g++) {
                if (best_value[g] > most || (best_value[g] == most && best_index[g] < at)) {
                    most = best_value[g];
                    at = best_index[g];
                }
            }
            picked[r] = at;
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
        taken = taken || picked[r] == t;
    }
    if (t != 0) {
        return;
    }
    float top = logits[row * ROUTED + picked[0]];
    float total = 0.0f;
    float raised[CHOSEN];
    for (uint r = 0; r < CHOSEN; r++) {
        raised[r] = exp(logits[row * ROUTED + picked[r]] - top);
        total += raised[r];
    }
    for (uint r = 0; r < CHOSEN; r++) {
        chosen[row * CHOSEN + r] = picked[r];
        weights[row * CHOSEN + r] = raised[r] / total;
    }
}

struct Pair {
    uint format;
    uint row_bytes;
    uint expert_bytes;
    uint shared_format;
    uint shared_row_bytes;
    uint count;
    uint columns;
};

inline float row_dot(device const uchar* row, uint format, uint columns, device const float* x, uint lane, uint lanes, uint first) {
    float w[32];
    float acc = 0.0f;
    for (uint c = first + lane; c < columns / 32; c += lanes) {
        chunk(row, format, c, columns, w);
        device const float* xr = x + c * 32;
        float part = 0.0f;
        for (uint l = 0; l < 32; l++) {
            part = fma(w[l], xr[l], part);
        }
        acc += part;
    }
    return acc;
}

kernel void experts_up(device const uchar* gate [[buffer(0)]], device const uchar* up [[buffer(1)]],
                       device const uchar* shared_gate [[buffer(2)]], device const uchar* shared_up [[buffer(3)]],
                       device const float* h [[buffer(4)]], device const uint* chosen [[buffer(5)]],
                       device float* act [[buffer(6)]], constant Pair& p [[buffer(7)]],
                       uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]],
                       uint group [[simdgroup_index_in_threadgroup]]) {
    uint j = at.x * 8 + group;
    uint row = at.y / SLOTS;
    uint slot = at.y % SLOTS;
    device const float* x = h + row * 2048;
    float g;
    float u;
    if (slot < CHOSEN) {
        ulong base = ulong(chosen[row * CHOSEN + slot]) * p.expert_bytes + ulong(j) * p.row_bytes;
        g = simd_sum(row_dot(gate + base, p.format, 2048, x, lane, 32, 0));
        u = simd_sum(row_dot(up + base, p.format, 2048, x, lane, 32, 0));
    } else {
        ulong base = ulong(j) * p.shared_row_bytes;
        g = simd_sum(row_dot(shared_gate + base, p.shared_format, 2048, x, lane, 32, 0));
        u = simd_sum(row_dot(shared_up + base, p.shared_format, 2048, x, lane, 32, 0));
    }
    if (lane == 0) {
        act[(row * SLOTS + slot) * INNER + j] = bf(bf(u) * silu(bf(g)));
    }
}

kernel void experts_down(device const uchar* down [[buffer(0)]], device const uchar* shared_down [[buffer(1)]],
                         device const float* act [[buffer(2)]], device const uint* chosen [[buffer(3)]],
                         device const float* shares [[buffer(4)]], device const float* logits [[buffer(5)]],
                         device float* out [[buffer(6)]], constant Pair& p [[buffer(7)]],
                         uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]],
                         uint group [[simdgroup_index_in_threadgroup]]) {
    uint d = at.x * 8 + group;
    uint row = at.y;
    uint half_ = lane / 16;
    uint inner = lane % 16;
    float ys[SLOTS];
    for (uint pass = 0; pass < 5; pass++) {
        uint slot = pass * 2 + half_;
        float part = 0.0f;
        if (slot < CHOSEN) {
            ulong base = ulong(chosen[row * CHOSEN + slot]) * p.expert_bytes + ulong(d) * p.row_bytes;
            part = row_dot(down + base, p.format, INNER, act + (row * SLOTS + slot) * INNER, inner, 16, 0);
        } else if (slot == CHOSEN) {
            part = row_dot(shared_down + ulong(d) * p.shared_row_bytes, p.shared_format, INNER, act + (row * SLOTS + slot) * INNER, inner, 16, 0);
        }
        part += simd_shuffle_xor(part, 8);
        part += simd_shuffle_xor(part, 4);
        part += simd_shuffle_xor(part, 2);
        part += simd_shuffle_xor(part, 1);
        float first = simd_shuffle(part, 0);
        float second = simd_shuffle(part, 16);
        ys[pass * 2] = bf(first);
        if (pass * 2 + 1 < SLOTS) {
            ys[pass * 2 + 1] = bf(second);
        }
    }
    if (lane != 0) {
        return;
    }
    float sum = 0.0f;
    for (uint r = 0; r < CHOSEN; r++) {
        sum += shares[row * CHOSEN + r] * ys[r];
    }
    sum += sig(logits[row * ROUTED + EXPERTS]) * ys[CHOSEN];
    out[row * 2048 + d] = bf(sum);
}
