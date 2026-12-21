constant uint FEW = 16;
constant uint ENTRY = 2 + 2 * FEW;

kernel void experts_list(device const uint* chosen [[buffer(0)]], device uint* list [[buffer(1)]],
                         constant uint* v [[buffer(2)]], uint t [[thread_index_in_threadgroup]]) {
    threadgroup atomic_uint next;
    uint count = v[0];
    if (t == 0) {
        atomic_store_explicit(&next, 1, memory_order_relaxed);
        device uint* shared = list + 1;
        shared[0] = EXPERTS;
        shared[1] = count;
        for (uint r = 0; r < count; r++) {
            shared[2 + 2 * r] = r;
            shared[3 + 2 * r] = CHOSEN;
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint rows[FEW];
    uint slots[FEW];
    uint found = 0;
    for (uint r = 0; r < count; r++) {
        for (uint slot = 0; slot < CHOSEN; slot++) {
            if (chosen[r * CHOSEN + slot] == t) {
                rows[found] = r;
                slots[found] = slot;
                found++;
            }
        }
    }
    if (found > 0) {
        uint at = atomic_fetch_add_explicit(&next, 1, memory_order_relaxed);
        device uint* entry = list + 1 + at * ENTRY;
        entry[0] = t;
        entry[1] = found;
        for (uint i = 0; i < found; i++) {
            entry[2 + 2 * i] = rows[i];
            entry[3 + 2 * i] = slots[i];
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (t == 0) {
        list[0] = atomic_load_explicit(&next, memory_order_relaxed);
    }
}

kernel void experts_up_rows(device const uchar* gate [[buffer(0)]], device const uchar* up [[buffer(1)]],
                            device const uchar* shared_gate [[buffer(2)]], device const uchar* shared_up [[buffer(3)]],
                            device const float* h [[buffer(4)]], device const uint* list [[buffer(5)]],
                            device float* act [[buffer(6)]], constant Pair& p [[buffer(7)]],
                            uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]],
                            uint group [[simdgroup_index_in_threadgroup]]) {
    if (at.y >= list[0]) {
        return;
    }
    device const uint* entry = list + 1 + at.y * ENTRY;
    uint expert = entry[0];
    uint found = entry[1];
    uint j = at.x * 8 + group;
    bool shared = expert == EXPERTS;
    ulong base = shared ? ulong(j) * p.shared_row_bytes : ulong(expert) * p.expert_bytes + ulong(j) * p.row_bytes;
    device const uchar* g_row = (shared ? shared_gate : gate) + base;
    device const uchar* u_row = (shared ? shared_up : up) + base;
    uint format = shared ? p.shared_format : p.format;
    float g_acc[FEW];
    float u_acc[FEW];
    for (uint i = 0; i < FEW; i++) {
        g_acc[i] = 0.0f;
        u_acc[i] = 0.0f;
    }
    float w[32];
    for (uint c = lane; c < 2048 / 32; c += 32) {
        chunk(g_row, format, c, 2048, w);
        for (uint i = 0; i < found; i++) {
            device const float* xr = h + entry[2 + 2 * i] * 2048 + c * 32;
            float part = 0.0f;
            for (uint l = 0; l < 32; l++) {
                part = fma(w[l], xr[l], part);
            }
            g_acc[i] += part;
        }
        chunk(u_row, format, c, 2048, w);
        for (uint i = 0; i < found; i++) {
            device const float* xr = h + entry[2 + 2 * i] * 2048 + c * 32;
            float part = 0.0f;
            for (uint l = 0; l < 32; l++) {
                part = fma(w[l], xr[l], part);
            }
            u_acc[i] += part;
        }
    }
    for (uint i = 0; i < found; i++) {
        float g = simd_sum(g_acc[i]);
        float u = simd_sum(u_acc[i]);
        if (lane == 0) {
            act[(entry[2 + 2 * i] * SLOTS + entry[3 + 2 * i]) * INNER + j] = bf(bf(u) * silu(bf(g)));
        }
    }
}

kernel void experts_down_rows(device const uchar* down [[buffer(0)]], device const uchar* shared_down [[buffer(1)]],
                              device const float* act [[buffer(2)]], device const uint* list [[buffer(3)]],
                              device float* ys [[buffer(4)]], constant Pair& p [[buffer(5)]],
                              uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]],
                              uint group [[simdgroup_index_in_threadgroup]]) {
    if (at.y >= list[0]) {
        return;
    }
    device const uint* entry = list + 1 + at.y * ENTRY;
    uint expert = entry[0];
    uint found = entry[1];
    uint d = at.x * 8 + group;
    bool shared = expert == EXPERTS;
    device const uchar* row = shared ? shared_down + ulong(d) * p.shared_row_bytes
                                     : down + ulong(expert) * p.expert_bytes + ulong(d) * p.row_bytes;
    uint format = shared ? p.shared_format : p.format;
    uint half_ = lane / 16;
    uint inner = lane % 16;
    for (uint pass = 0; pass < (found + 1) / 2; pass++) {
        uint i = pass * 2 + half_;
        float part = 0.0f;
        uint target = 0;
        if (i < found) {
            target = entry[2 + 2 * i] * SLOTS + entry[3 + 2 * i];
            part = row_dot(row, format, INNER, act + target * INNER, inner, 16, 0);
        }
        part += simd_shuffle_xor(part, 8);
        part += simd_shuffle_xor(part, 4);
        part += simd_shuffle_xor(part, 2);
        part += simd_shuffle_xor(part, 1);
        if (inner == 0 && i < found) {
            ys[ulong(target) * 2048 + d] = bf(part);
        }
    }
}
