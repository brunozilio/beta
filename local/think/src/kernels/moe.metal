struct Moe {
    uint format;
    uint count;
};

template <uint F, typename Rows>
inline void sums_into(device const uchar* w, uint rows, uint columns, uint column0, Rows row_at, uint valid,
                      uint part, uint split, threadgroup const half2* table, ushort lane, threadgroup float (*parts)[32]) {
    uint groups = columns / 32;
    if (valid <= 2) {
        float sums[2] = {0.0f, 0.0f};
        uint first = part * groups / split;
        uint last = (part + 1) * groups / split;
        column_part<F>(w, rows, columns, column0 + lane, first, last, row_at(0), row_at(min(1u, valid - 1)), valid, table, sums);
        parts[0][lane] = sums[0];
        parts[1][lane] = sums[1];
        return;
    }
    matrix_part<F>(w, rows, columns, column0, row_at, valid, part, groups, split, table, lane, parts);
}

template <typename Rows>
inline void any_sums(uint format, device const uchar* w, uint rows, uint columns, uint column0, Rows row_at,
                     uint valid, uint part, uint split, threadgroup const half2* table, ushort lane,
                     threadgroup float (*parts)[32]) {
    switch (format) {
    case Q4K:
        return sums_into<Q4K>(w, rows, columns, column0, row_at, valid, part, split, table, lane, parts);
    case Q5K:
        return sums_into<Q5K>(w, rows, columns, column0, row_at, valid, part, split, table, lane, parts);
    case Q6K:
        return sums_into<Q6K>(w, rows, columns, column0, row_at, valid, part, split, table, lane, parts);
    case IQ4XS:
        return sums_into<IQ4XS>(w, rows, columns, column0, row_at, valid, part, split, table, lane, parts);
    default:
        return sums_into<Q8>(w, rows, columns, column0, row_at, valid, part, split, table, lane, parts);
    }
}

kernel void moe_up(device const uchar* gate [[buffer(0)]], device const uchar* up [[buffer(1)]],
                   device const uchar* shared_gate [[buffer(2)]], device const uchar* shared_up [[buffer(3)]],
                   device const float* h [[buffer(4)]], device const uint* list [[buffer(5)]],
                   device const uint* tiles [[buffer(6)]], device float* act [[buffer(7)]],
                   constant Moe& m [[buffer(8)]], uint2 at [[threadgroup_position_in_grid]],
                   ushort lane [[thread_index_in_simdgroup]], ushort group [[simdgroup_index_in_threadgroup]],
                   ushort tid [[thread_index_in_threadgroup]]) {
    if (at.y >= tiles[0]) {
        return;
    }
    threadgroup half2 table[256];
    threadgroup float parts[8][16][32];
    uint expert = tiles[1 + at.y * 3];
    uint start = tiles[2 + at.y * 3];
    uint valid = tiles[3 + at.y * 3];
    bool shared = expert == EXPERTS;
    uint format = shared ? Q8 : m.format;
    if (format == IQ4XS) {
        pair_table(table, tid, 256);
    }
    device const uchar* w = group < 4 ? (shared ? shared_gate : gate) : (shared ? shared_up : up);
    w += shared ? 0 : ulong(expert) * plane_bytes(layout_of(format), INNER, 2048);
    uint column0 = at.x * 32;
    auto row_at = [&](uint r) { return h + ulong(list[start + r] / SLOTS) * 2048; };
    any_sums(format, w, INNER, 2048, column0, row_at, valid, group % 4, 4, table, lane, parts[group]);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint i = tid; i < valid * 32; i += 256) {
        uint row = i / 32;
        uint column = i % 32;
        float g = 0.0f;
        float u = 0.0f;
        for (uint s = 0; s < 4; ++s) {
            g += parts[s][row][column];
            u += parts[4 + s][row][column];
        }
        act[ulong(list[start + row]) * INNER + column0 + column] = bf(bf(u) * silu(bf(g)));
    }
}

kernel void moe_down(device const uchar* down [[buffer(0)]], device const uchar* shared_down [[buffer(1)]],
                     device const float* act [[buffer(2)]], device const uint* list [[buffer(3)]],
                     device const uint* tiles [[buffer(4)]], device float* ys [[buffer(5)]],
                     constant Moe& m [[buffer(6)]], uint2 at [[threadgroup_position_in_grid]],
                     ushort lane [[thread_index_in_simdgroup]], ushort group [[simdgroup_index_in_threadgroup]],
                     ushort tid [[thread_index_in_threadgroup]]) {
    if (at.y >= tiles[0]) {
        return;
    }
    threadgroup half2 table[256];
    threadgroup float parts[8][16][32];
    uint expert = tiles[1 + at.y * 3];
    uint start = tiles[2 + at.y * 3];
    uint valid = tiles[3 + at.y * 3];
    bool shared = expert == EXPERTS;
    uint format = shared ? Q8 : m.format;
    if (format == IQ4XS) {
        pair_table(table, tid, 256);
    }
    device const uchar* w = shared ? shared_down : down + ulong(expert) * plane_bytes(layout_of(format), 2048, INNER);
    uint column0 = at.x * 32;
    auto row_at = [&](uint r) { return act + ulong(list[start + r]) * INNER; };
    any_sums(format, w, 2048, INNER, column0, row_at, valid, group, 8, table, lane, parts[group]);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint i = tid; i < valid * 32; i += 256) {
        uint row = i / 32;
        uint column = i % 32;
        float total = 0.0f;
        for (uint s = 0; s < 8; ++s) {
            total += parts[s][row][column];
        }
        ys[ulong(list[start + row]) * 2048 + column0 + column] = bf(total);
    }
}

#pragma clang fp reassociate(on)
