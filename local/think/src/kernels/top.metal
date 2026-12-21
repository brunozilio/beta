constant uint KEPT = 32;
constant uint SPAN = 512;
constant uint MOST_CHUNKS = 1024;
constant uint ROOM = 2048;
constant uint NONE = 0xFFFFFFFFu;

inline bool above(float a, uint ai, float b, uint bi) {
    return a > b || (a == b && ai < bi);
}

kernel void top_first(device const float* x [[buffer(0)]], device float* highs [[buffer(1)]],
                      constant uint* v [[buffer(2)]], uint2 at [[threadgroup_position_in_grid]],
                      uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    uint chunk = at.x * 8 + group;
    if (chunk >= v[2]) {
        return;
    }
    device const float* row = x + ulong(at.y) * v[1];
    float high = -INFINITY;
    for (uint j = 0; j < SPAN / 32; j++) {
        uint i = chunk * SPAN + j * 32 + lane;
        if (i < v[0]) {
            high = max(high, row[i]);
        }
    }
    high = simd_max(high);
    if (lane == 0) {
        highs[at.y * v[2] + chunk] = high;
    }
}

kernel void top_last(device const float* x [[buffer(0)]], device const float* highs [[buffer(1)]],
                     device float* out [[buffer(2)]], constant uint* v [[buffer(3)]],
                     uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]]) {
    threadgroup float tops[MOST_CHUNKS];
    threadgroup float values[ROOM];
    threadgroup uint indices[ROOM];
    threadgroup atomic_uint found;
    threadgroup float floor;
    uint row = at.y;
    uint chunks = v[2];
    device const float* xs = x + ulong(row) * v[1];
    if (t < chunks) {
        tops[t] = highs[row * chunks + t];
    }
    if (t == 0) {
        floor = -INFINITY;
        atomic_store_explicit(&found, 0u, memory_order_relaxed);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (t < chunks && chunks > KEPT) {
        uint rank = 0;
        for (uint k = 0; k < chunks; k++) {
            rank += above(tops[k], k, tops[t], t) ? 1u : 0u;
        }
        if (rank == KEPT - 1) {
            floor = tops[t];
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float least = floor;
    for (uint c = t / SPAN; c < chunks; c += 1024 / SPAN) {
        if (tops[c] < least) {
            continue;
        }
        uint i = c * SPAN + t % SPAN;
        float value = i < v[0] ? xs[i] : -INFINITY;
        if (i < v[0] && value >= least) {
            uint slot = atomic_fetch_add_explicit(&found, 1u, memory_order_relaxed);
            if (slot < ROOM) {
                values[slot] = value;
                indices[slot] = i;
            }
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint count = min(atomic_load_explicit(&found, memory_order_relaxed), ROOM);
    device float* to = out + ulong(row) * KEPT * 2;
    for (uint i = t; i < count; i += 1024) {
        uint rank = 0;
        for (uint j = 0; j < count; j++) {
            rank += above(values[j], indices[j], values[i], indices[i]) ? 1u : 0u;
        }
        if (rank < KEPT) {
            to[rank * 2] = values[i];
            to[rank * 2 + 1] = as_type<float>(indices[i]);
        }
    }
    if (t >= count && t < KEPT) {
        to[t * 2] = -INFINITY;
        to[t * 2 + 1] = as_type<float>(NONE);
    }
}
