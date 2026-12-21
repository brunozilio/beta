inline ushort2 quad_at(ushort lane) {
    return ushort2(((lane >> 3) & 1) * 8 + (lane & 1) * 4, ((lane >> 4) & 1) * 4 + ((lane >> 1) & 3));
}

inline uint2 quad_offset(uint e) {
    return uint2(e / 8 % 2 * 16 + e % 4, (e / 16 * 2 + e / 4 % 2) * 8);
}

inline float tile_chain(thread const half4* v, device const float* x) {
    device const float4* xr = (device const float4*)x;
    float sum = 0.0f;
    for (ushort i = 0; i < 8; ++i) {
        float4 w = float4(v[i]);
        float4 a = xr[i];
        sum = sum + w.x * a.x;
        sum = sum + w.y * a.y;
        sum = sum + w.z * a.z;
        sum = sum + w.w * a.w;
    }
    return sum;
}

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
                        uint first, uint last, uint stride, threadgroup const half2* table, ushort lane,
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
    for (uint g = first; g < last; g += stride) {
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

