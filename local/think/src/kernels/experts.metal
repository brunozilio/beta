constant uint EXPERTS = 256;
constant uint CHOSEN = 8;
constant uint INNER = 512;
constant uint SLOTS = 9;
constant uint ROUTED = 257;

kernel void route(device const float* logits [[buffer(0)]], device uint* chosen [[buffer(1)]],
                  device float* weights [[buffer(2)]], constant uint* v [[buffer(3)]],
                  uint row [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                  uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float values[64];
    threadgroup uint indices[64];
    float mine = logits[row * ROUTED + t];
    bool taken = false;
    for (uint r = 0; r < CHOSEN; r++) {
        float value = taken ? -INFINITY : mine;
        float top = simd_max(value);
        uint index = simd_min(value == top && !taken ? t : 0xFFFFFFFFu);
        taken = taken || index == t;
        if (lane == 0) {
            values[group * CHOSEN + r] = top;
            indices[group * CHOSEN + r] = index;
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (group != 0) {
        return;
    }
    float a = values[lane];
    float b = values[lane + 32];
    uint ia = indices[lane];
    uint ib = indices[lane + 32];
    float picked[CHOSEN];
    uint at[CHOSEN];
    for (uint r = 0; r < CHOSEN; r++) {
        bool first = a > b || (a == b && ia < ib);
        float value = first ? a : b;
        uint index = first ? ia : ib;
        float top = simd_max(value);
        uint best = simd_min(value == top ? index : 0xFFFFFFFFu);
        if (best == ia) {
            a = -INFINITY;
            ia = 0xFFFFFFFFu;
        } else if (best == ib) {
            b = -INFINITY;
            ib = 0xFFFFFFFFu;
        }
        picked[r] = top;
        at[r] = best;
    }
    if (lane != 0) {
        return;
    }
    float total = 0.0f;
    float raised[CHOSEN];
    for (uint r = 0; r < CHOSEN; r++) {
        raised[r] = exp(picked[r] - picked[0]);
        total += raised[r];
    }
    for (uint r = 0; r < CHOSEN; r++) {
        chosen[row * CHOSEN + r] = at[r];
        weights[row * CHOSEN + r] = raised[r] / total;
    }
}
