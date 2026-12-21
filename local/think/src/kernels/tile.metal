struct Tiling {
    uint format;
    uint columns;
    uint outputs;
    uint count;
    uint padded;
    uint x_stride;
    uint y_stride;
    uint mode;
    uint splits;
    uint unused;
    uint skip;
};

inline float split_total(float own, uint self, uint splits, device const float* partials, ulong stride) {
    float total = 0.0f;
    for (uint s = 0; s < splits; ++s) {
        total += s == self ? own : partials[s * stride];
    }
    return total;
}

kernel void linear_column(device const uchar* weights [[buffer(0)]], device const float* x [[buffer(1)]],
                          device float* y [[buffer(2)]], device float* partials [[buffer(3)]],
                          device atomic_uint* counters [[buffer(4)]], constant Tiling& s [[buffer(5)]],
                          uint2 at [[threadgroup_position_in_grid]], ushort lane [[thread_index_in_simdgroup]],
                          ushort group [[simdgroup_index_in_threadgroup]], ushort tid [[thread_index_in_threadgroup]]) {
    threadgroup float parts[8][2][32];
    threadgroup uint arrival;
    uint groups = s.columns / 32;
    uint column = at.x * 32 + lane;
    uint rows = min(2u, s.count);
    uint begin = at.y * groups / s.splits;
    uint end = (at.y + 1) * groups / s.splits;
    uint first = begin + group * (end - begin) / 8;
    uint last = begin + (group + 1) * (end - begin) / 8;
    device const float* xs = x + ulong(s.skip) * s.x_stride;
    float sums[2] = {0.0f, 0.0f};
    if (s.format == AF4) {
        column_part<AF4>(weights, s.padded, s.columns, column, first, last, xs, xs + s.x_stride, rows, nullptr, sums);
    } else {
        column_part<Q8>(weights, s.padded, s.columns, column, first, last, xs, xs + s.x_stride, rows, nullptr, sums);
    }
    parts[group][0][lane] = sums[0];
    parts[group][1][lane] = sums[1];
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float totals[2] = {0.0f, 0.0f};
    for (ushort r = 0; r < 2; ++r) {
        for (ushort g = 0; g < 8; ++g) {
            totals[r] += parts[g][r][lane];
        }
    }
    bool real = tid < 32 && column < s.outputs;
    if (s.splits > 1) {
        ulong stride = ulong(rows) * s.outputs;
        for (ushort r = 0; r < rows; ++r) {
            if (real) {
                partials[at.y * stride + r * s.outputs + column] = totals[r];
            }
        }
        if (!arrive_last(counters + at.x, s.splits, tid, &arrival)) {
            return;
        }
        for (ushort r = 0; r < rows; ++r) {
            if (real) {
                totals[r] = split_total(totals[r], at.y, s.splits, partials + r * s.outputs + column, stride);
            }
        }
        if (tid == 0) {
            atomic_store_explicit(counters + at.x, 0u, memory_order_relaxed);
        }
    }
    for (ushort r = 0; r < rows; ++r) {
        if (real) {
            y[ulong(r) * s.y_stride + column] = finish(totals[r], s.mode);
        }
    }
}

kernel void linear_matrix(device const uchar* weights [[buffer(0)]], device const float* x [[buffer(1)]],
                          device float* y [[buffer(2)]], device float* partials [[buffer(3)]],
                          device atomic_uint* counters [[buffer(4)]], constant Tiling& s [[buffer(5)]],
                          uint2 at [[threadgroup_position_in_grid]], ushort lane [[thread_index_in_simdgroup]],
                          ushort group [[simdgroup_index_in_threadgroup]], ushort tid [[thread_index_in_threadgroup]]) {
    threadgroup float parts[8][16][32];
    threadgroup uint arrival;
    uint groups = s.columns / 32;
    uint column0 = at.x * 32;
    uint split = at.y % s.splits;
    uint row0 = at.y / s.splits * 16;
    uint begin = split * groups / s.splits;
    uint end = (split + 1) * groups / s.splits;
    uint live = min(16u, s.count - row0);
    auto row_at = [&](uint r) { return x + ulong(s.skip + row0 + r) * s.x_stride; };
    if (s.format == AF4) {
        matrix_part<AF4>(weights, s.padded, s.columns, column0, row_at, live, begin + group, end, 8, nullptr, lane, parts[group]);
    } else {
        matrix_part<Q8>(weights, s.padded, s.columns, column0, row_at, live, begin + group, end, 8, nullptr, lane, parts[group]);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float totals[2] = {0.0f, 0.0f};
    for (uint o = 0; o < 2; ++o) {
        uint index = tid + o * 256;
        for (uint g = 0; g < 8; ++g) {
            totals[o] += parts[g][index / 32][index % 32];
        }
    }
    if (s.splits > 1) {
        ulong stride = ulong(live) * s.outputs;
        for (uint o = 0; o < 2; ++o) {
            uint index = tid + o * 256;
            uint row = index / 32;
            uint column = column0 + index % 32;
            if (row < live && column < s.outputs) {
                partials[split * stride + row * s.outputs + column] = totals[o];
            }
        }
        if (!arrive_last(counters + at.x, s.splits, tid, &arrival)) {
            return;
        }
        for (uint o = 0; o < 2; ++o) {
            uint index = tid + o * 256;
            uint row = index / 32;
            uint column = column0 + index % 32;
            if (row < live && column < s.outputs) {
                totals[o] = split_total(totals[o], split, s.splits, partials + row * s.outputs + column, stride);
            }
        }
        if (tid == 0) {
            atomic_store_explicit(counters + at.x, 0u, memory_order_relaxed);
        }
    }
    for (uint o = 0; o < 2; ++o) {
        uint index = tid + o * 256;
        uint row = index / 32;
        uint column = column0 + index % 32;
        if (row < live && column < s.outputs) {
            y[ulong(row0 + row) * s.y_stride + column] = finish(totals[o], s.mode);
        }
    }
}

inline uint tile_slot(uint e) {
    return 8 * ((e >> 2) & 3) + 4 * (e >> 4) + (e & 3);
}

kernel void rescore(device const char* tiles [[buffer(0)]], device const float* last [[buffer(1)]],
                    device float* ranked [[buffer(2)]], constant uint* v [[buffer(3)]],
                    uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]]) {
    uint columns = v[0];
    uint padded = v[1];
    device float* pair = ranked + (at.y * v[2] + at.x) * 2;
    uint token = as_type<uint>(pair[1]);
    if (token == 0xFFFFFFFFu) {
        return;
    }
    uint groups = columns / 32;
    device const float* x = last + (at.y + v[3]) * columns;
    device const half* scales = (device const half*)(tiles + ulong(padded) * columns);
    float total = 0.0f;
    for (uint g = lane; g < groups; g += 32) {
        ulong place = (ulong(token / 64) * groups + g) * 64 + token % 64;
        device const char* codes = tiles + place * 32;
        float part = 0.0f;
        for (uint e = 0; e < 32; e++) {
            part = fma(float(codes[tile_slot(e)]), x[g * 32 + e], part);
        }
        total = fma(float(scales[place]), part, total);
    }
    total = simd_sum(total);
    if (lane == 0) {
        pair[0] = total;
    }
}
