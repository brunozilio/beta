#pragma clang fp reassociate(off)
#include <MetalPerformancePrimitives/MetalPerformancePrimitives.h>
using namespace mpp::tensor_ops;

constant uint TILE = 64;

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

inline bool arrive_last(device atomic_uint* counter, uint splits, uint tid, threadgroup uint* arrival) {
    atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
    threadgroup_barrier(mem_flags::mem_none);
    if (tid == 0) {
        *arrival = atomic_fetch_add_explicit(counter, 1u, memory_order_relaxed);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (*arrival != splits - 1) {
        return false;
    }
    atomic_thread_fence(mem_flags::mem_device, memory_order_seq_cst, thread_scope_device);
    return true;
}

inline float split_total(float own, uint self, uint splits, device const float* partials, ulong stride) {
    float total = 0.0f;
    for (uint s = 0; s < splits; ++s) {
        total += s == self ? own : partials[s * stride];
    }
    return total;
}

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
    ulong place = ulong(column / TILE) * groups * TILE + column % TILE;
    device const uint4* codes = (device const uint4*)(weights + place * 32);
    device const half* scales = (device const half*)(weights + ulong(s.padded) * s.columns) + place;
    device const float* xs = x + ulong(s.skip) * s.x_stride;
    float sums[2] = {0.0f, 0.0f};
    for (uint g = first; g < last; ++g) {
        uint4 q0 = codes[g * TILE * 2];
        uint4 q1 = codes[g * TILE * 2 + 1];
        half d = scales[g * TILE];
        half4 v[8];
        v[0] = half4(as_type<char4>(q0.x)) * d;
        v[4] = half4(as_type<char4>(q0.y)) * d;
        v[1] = half4(as_type<char4>(q0.z)) * d;
        v[5] = half4(as_type<char4>(q0.w)) * d;
        v[2] = half4(as_type<char4>(q1.x)) * d;
        v[6] = half4(as_type<char4>(q1.y)) * d;
        v[3] = half4(as_type<char4>(q1.z)) * d;
        v[7] = half4(as_type<char4>(q1.w)) * d;
        for (ushort r = 0; r < 2; ++r) {
            if (r < rows) {
                sums[r] += tile_chain(v, xs + r * s.x_stride + g * 32);
            }
        }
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
    device const float* xs = x + ulong(s.skip + row0) * s.x_stride + coord.x;
    device const float* r0 = xs + min(uint(coord.y), live - 1) * s.x_stride;
    device const float* r1 = xs + min(uint(coord.y) + 8, live - 1) * s.x_stride;
    ulong place = ulong(column0 / TILE) * groups * TILE + column0 % TILE + coord.y;
    device const uchar* codes = weights + place * 32 + 8 * (coord.x / 4);
    device const half* scales = (device const half*)(weights + ulong(s.padded) * s.columns) + place;
    for (uint g = begin + group; g < end; g += 8) {
        for (ushort j = 0; j < 4; ++j) {
            uint2 q = *(device const uint2*)(codes + (ulong(g) * TILE + 8 * j) * 32);
            half d = scales[g * TILE + 8 * j];
            half4 lo = half4(as_type<char4>(q.x)) * d;
            half4 hi = half4(as_type<char4>(q.y)) * d;
            for (ushort i = 0; i < 4; ++i) {
                right[4 * j + i] = lo[i];
                right2[4 * j + i] = hi[i];
            }
        }
        float4 a0 = *(device const float4*)(r0 + g * 32);
        float4 a1 = *(device const float4*)(r1 + g * 32);
        float4 b0 = *(device const float4*)(r0 + g * 32 + 16);
        float4 b1 = *(device const float4*)(r1 + g * 32 + 16);
        for (ushort i = 0; i < 4; ++i) {
            left[i] = bfloat(a0[i]);
            left[4 + i] = bfloat(a1[i]);
            left2[i] = bfloat(b0[i]);
            left2[4 + i] = bfloat(b1[i]);
        }
        op.run(left, right, sums);
        op.run(left2, right2, sums);
    }
    for (ushort e = 0; e < 16; ++e) {
        uint2 o = quad_offset(e);
        uint row = coord.y + o.y;
        if (row < live) {
            parts[group][row][coord.x + o.x] = sums[e];
        }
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

#pragma clang fp reassociate(on)
