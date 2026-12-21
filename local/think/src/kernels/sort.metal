constant uint SORT_ROWS = 16;

kernel void experts_sort(device const uint* chosen [[buffer(0)]], device uint* list [[buffer(1)]],
                         device uint* tiles [[buffer(2)]], constant uint* v [[buffer(3)]],
                         uint e [[thread_index_in_threadgroup]]) {
    threadgroup uint counts[EXPERTS + 1];
    threadgroup uint starts[EXPERTS + 1];
    threadgroup uint tile_starts[EXPERTS + 1];
    uint count = v[0];
    uint mine = 0;
    if (e < EXPERTS) {
        for (uint i = 0; i < count * CHOSEN; i++) {
            mine += chosen[i] == e ? 1 : 0;
        }
    } else {
        mine = count;
    }
    counts[e] = mine;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (e == 0) {
        uint at = 0;
        uint tile = 0;
        for (uint i = 0; i <= EXPERTS; i++) {
            starts[i] = at;
            tile_starts[i] = tile;
            at += counts[i];
            tile += (counts[i] + SORT_ROWS - 1) / SORT_ROWS;
        }
        tiles[0] = tile;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint at = starts[e];
    if (e < EXPERTS) {
        for (uint i = 0; i < count * CHOSEN; i++) {
            if (chosen[i] == e) {
                list[at] = (i / CHOSEN) * SLOTS + i % CHOSEN;
                at += 1;
            }
        }
    } else {
        for (uint row = 0; row < count; row++) {
            list[at + row] = row * SLOTS + CHOSEN;
        }
    }
    uint tile = tile_starts[e];
    for (uint first = 0; first < mine; first += SORT_ROWS) {
        tiles[1 + tile * 3] = e;
        tiles[1 + tile * 3 + 1] = starts[e] + first;
        tiles[1 + tile * 3 + 2] = min(SORT_ROWS, mine - first);
        tile += 1;
    }
}
