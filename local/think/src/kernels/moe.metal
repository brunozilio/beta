struct Moe {
    uint format;
    uint count;
};

template <uint F>
inline void column_part(device const uchar* w, uint rows, uint columns, uint column, uint first, uint last,
                        device const float* x0, device const float* x1, uint valid,
                        threadgroup const half2* table, thread float* sums) {
    constexpr Layout l = layout_const<F>();
    uint groups = columns / 32;
    ulong tile = column / TILE;
    ulong inside = column % TILE;
    device const uchar* p0 = w + ((tile * groups + first) * TILE + inside) * l.p0;
    device const uchar* p1 = w + ulong(rows) * groups * l.p0 + ((tile * groups + first) * TILE + inside) * l.p1;
    device const uchar* units = w + ulong(rows) * groups * (l.p0 + l.p1) + (tile * (groups / l.groups) * TILE + inside) * l.meta;
    uint4 a;
    uint4 b;
    group_load<F>(p0, p1, a, b);
    for (uint g = first; g < last; ++g) {
        device const uchar* m = units + ulong(g / l.groups) * TILE * l.meta;
        float4 k = coef<F>(meta_load<F>(m), m, g % l.groups);
        half4 v[8];
        for (ushort c = 0; c < 4; ++c) {
            chunk_open<F>(group_chunk<F>(a, b, c), k, table, v[c], v[4 + c]);
        }
        if (g + 1 < last) {
            p0 += TILE * l.p0;
            p1 += TILE * l.p1;
            group_load<F>(p0, p1, a, b);
        }
        sums[0] += tile_chain(v, x0 + g * 32);
        if (valid > 1) {
            sums[1] += tile_chain(v, x1 + g * 32);
        }
    }
}

template <typename Op, typename Left, typename Right, typename Sums>
inline void fragment_step(thread Op& op, thread Left& left, thread Left& left2, thread Right& right,
                          thread Right& right2, thread Sums& sums, device const float* r0, device const float* r1) {
    float4 a0 = *(device const float4*)r0;
    float4 a1 = *(device const float4*)r1;
    float4 b0 = *(device const float4*)(r0 + 16);
    float4 b1 = *(device const float4*)(r1 + 16);
    for (ushort i = 0; i < 4; ++i) {
        left[i] = bfloat(a0[i]);
        left[4 + i] = bfloat(a1[i]);
        left2[i] = bfloat(b0[i]);
        left2[4 + i] = bfloat(b1[i]);
    }
    op.run(left, right, sums);
    op.run(left2, right2, sums);
}

template <uint F, typename Rows>
inline void matrix_part(device const uchar* w, uint rows, uint columns, uint column0, Rows row_at, uint valid,
                        uint first, uint stride, threadgroup const half2* table, ushort lane,
                        threadgroup float (*parts)[32]) {
    constexpr Layout l = layout_const<F>();
    constexpr auto shape = matmul2d_descriptor(16, 32, 16, false, true, false, matmul2d_descriptor::mode::multiply_accumulate);
    matmul2d<shape, execution_simdgroup> op;
    auto left = op.get_left_input_cooperative_tensor<bfloat, half, float>();
    auto left2 = op.get_left_input_cooperative_tensor<bfloat, half, float>();
    auto right = op.get_right_input_cooperative_tensor<bfloat, half, float>();
    auto right2 = op.get_right_input_cooperative_tensor<bfloat, half, float>();
    auto sums = op.get_destination_cooperative_tensor<decltype(left), decltype(right), float>();
    for (ushort e = 0; e < sums.get_capacity(); ++e) {
        sums[e] = 0.0f;
    }
    ushort2 coord = quad_at(lane);
    device const float* r0 = row_at(min(uint(coord.y), valid - 1)) + coord.x;
    device const float* r1 = row_at(min(uint(coord.y) + 8, valid - 1)) + coord.x;
    uint groups = columns / 32;
    ulong tile = column0 / TILE;
    ulong inside = column0 % TILE + coord.y;
    device const uchar* c0 = w + ((tile * groups) * TILE + inside) * l.p0;
    device const uchar* c1 = w + ulong(rows) * groups * l.p0 + ((tile * groups) * TILE + inside) * l.p1;
    device const uchar* cm = w + ulong(rows) * groups * (l.p0 + l.p1) + (tile * (groups / l.groups) * TILE + inside) * l.meta;
    for (uint g = first; g < groups; g += stride) {
        device const uchar* g0 = c0 + ulong(g) * TILE * l.p0;
        device const uchar* g1 = c1 + ulong(g) * TILE * l.p1;
        device const uchar* gm = cm + ulong(g / l.groups) * TILE * l.meta;
        for (ushort j = 0; j < 4; ++j) {
            device const uchar* m = gm + 8 * j * l.meta;
            float4 k = coef<F>(meta_load<F>(m), m, g % l.groups);
            half4 lo;
            half4 hi;
            chunk_open<F>(chunk_load<F>(g0 + 8 * j * l.p0, g1 + 8 * j * l.p1, coord.x / 4), k, table, lo, hi);
            for (ushort i = 0; i < 4; ++i) {
                right[4 * j + i] = lo[i];
                right2[4 * j + i] = hi[i];
            }
        }
        fragment_step(op, left, left2, right, right2, sums, r0 + g * 32, r1 + g * 32);
    }
    for (ushort e = 0; e < 16; ++e) {
        uint2 o = quad_offset(e);
        parts[coord.y + o.y][coord.x + o.x] = sums[e];
    }
}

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
    matrix_part<F>(w, rows, columns, column0, row_at, valid, part, split, table, lane, parts);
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
