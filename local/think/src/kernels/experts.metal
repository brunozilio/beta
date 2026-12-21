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
