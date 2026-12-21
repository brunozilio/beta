constant uint SORT_ROWS = 16;
constant uint MOST_ROUTES = 4096;

kernel void experts_sort(device const uint* chosen [[buffer(0)]], device uint* list [[buffer(1)]],
                         device uint* tiles [[buffer(2)]], device uint* grids [[buffer(3)]], constant uint* v [[buffer(4)]],
                         uint e [[thread_index_in_threadgroup]], uint lane [[thread_index_in_simdgroup]],
                         uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup ushort routes[MOST_ROUTES];
    threadgroup uint2 totals[9];
    uint count = v[0];
    uint entries = min(count * CHOSEN, MOST_ROUTES);
    for (uint i = e; i < entries; i += EXPERTS + 1) {
        routes[i] = ushort(chosen[i]);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint mine = 0;
    if (e < EXPERTS) {
        for (uint i = 0; i < entries; i++) {
            mine += routes[i] == e ? 1 : 0;
        }
    } else {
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
    } else {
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
