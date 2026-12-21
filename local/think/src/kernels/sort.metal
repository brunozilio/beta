constant uint SORT_ROWS = 16;
constant uint MOST_ROUTES = 4096;
constant uint SORT_THREADS = 288;

inline void group_routes(device const uint* chosen, device uint* list, device uint* tiles, device uint* grids,
                         uint count, uint e, uint lane, uint group, threadgroup ushort* routes,
                         threadgroup uint2* totals) {
    uint entries = min(count * CHOSEN, MOST_ROUTES);
    for (uint i = e; i < entries; i += SORT_THREADS) {
        routes[i] = ushort(chosen[i]);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint mine = 0;
    if (e < EXPERTS) {
        for (uint i = 0; i < entries; i++) {
            mine += routes[i] == e ? 1 : 0;
        }
    } else if (e == EXPERTS) {
        mine = count;
    }
    uint2 own = uint2(mine, (mine + SORT_ROWS - 1) / SORT_ROWS);
    uint2 before = uint2(simd_prefix_exclusive_sum(own.x), simd_prefix_exclusive_sum(own.y));
    uint2 all = uint2(simd_sum(own.x), simd_sum(own.y));
    if (lane == 0) {
        totals[group] = all;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint g = 0; g < group; g++) {
        before += totals[g];
    }
    if (e == EXPERTS) {
        uint total = before.y + own.y;
        tiles[0] = total;
        grids[0] = INNER / 32;
        grids[1] = total;
        grids[2] = 1;
        grids[3] = 2048 / 32;
        grids[4] = total;
        grids[5] = 1;
    }
    uint at = before.x;
    if (e < EXPERTS) {
        for (uint i = 0; i < entries && at < before.x + mine; i++) {
            if (routes[i] == e) {
                list[at] = (i / CHOSEN) * SLOTS + i % CHOSEN;
                at += 1;
            }
        }
    } else if (e == EXPERTS) {
        for (uint row = 0; row < count; row++) {
            list[at + row] = row * SLOTS + CHOSEN;
        }
    }
    uint tile = before.y;
    for (uint first = 0; first < mine; first += SORT_ROWS) {
        tiles[1 + tile * 3] = e;
        tiles[1 + tile * 3 + 1] = before.x + first;
        tiles[1 + tile * 3 + 2] = min(SORT_ROWS, mine - first);
        tile += 1;
    }
}

inline void pick_routes(threadgroup const float* values, threadgroup const uint* indices, uint lane,
                        device uint* chosen, device float* weights) {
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
        chosen[r] = at[r];
        weights[r] = raised[r] / total;
    }
}

kernel void route(device const float* logits [[buffer(0)]], device uint* chosen [[buffer(1)]],
                  device float* weights [[buffer(2)]], device uint* list [[buffer(3)]],
                  device uint* tiles [[buffer(4)]], device uint* grids [[buffer(5)]],
                  device atomic_uint* counter [[buffer(6)]], constant uint* v [[buffer(7)]],
                  uint row [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                  uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float values[64];
    threadgroup uint indices[64];
    threadgroup ushort routes[MOST_ROUTES];
    threadgroup uint2 totals[9];
    threadgroup uint arrival;
    float mine = t < EXPERTS ? logits[row * ROUTED + t] : -INFINITY;
    bool taken = false;
    for (uint r = 0; r < CHOSEN; r++) {
        float value = taken ? -INFINITY : mine;
        float top = simd_max(value);
        uint index = simd_min(value == top && !taken ? t : 0xFFFFFFFFu);
        taken = taken || index == t;
        if (lane == 0 && group < 8) {
            values[group * CHOSEN + r] = top;
            indices[group * CHOSEN + r] = index;
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (group == 0) {
        pick_routes(values, indices, lane, chosen + row * CHOSEN, weights + row * CHOSEN);
    }
    if (!arrive_last(counter, v[0], t, &arrival)) {
        return;
    }
    group_routes(chosen, list, tiles, grids, v[0], t, lane, group, routes, totals);
    if (t == 0) {
        atomic_store_explicit(counter, 0u, memory_order_relaxed);
    }
}
