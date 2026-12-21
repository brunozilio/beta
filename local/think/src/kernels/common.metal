#include <metal_stdlib>
using namespace metal;

inline float bf(float x) {
    uint bits = as_type<uint>(x);
    bits += 0x7FFFu + ((bits >> 16) & 1u);
    return as_type<float>(bits & 0xFFFF0000u);
}

inline float sig(float x) {
    return 1.0f / (1.0f + fast::exp2(-1.442695041f * x));
}

inline float silu(float x) {
    return x * sig(x);
}

inline half load_half(device const uchar* at) {
    return as_type<half>(ushort(ushort(at[0]) | (ushort(at[1]) << 8)));
}

inline float load_bf16(device const uchar* at) {
    return as_type<float>((uint(at[0]) << 16) | (uint(at[1]) << 24));
}

inline float load_float(device const uchar* at) {
    return as_type<float>(uint(at[0]) | (uint(at[1]) << 8) | (uint(at[2]) << 16) | (uint(at[3]) << 24));
}

inline float group_sum(float value, threadgroup float* room, uint lane, uint group, uint groups) {
    float part = simd_sum(value);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (lane == 0) {
        room[group] = part;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float total = 0.0f;
    for (uint i = 0; i < groups; i++) {
        total += room[i];
    }
    return total;
}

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

kernel void copy_rows(device const float* from [[buffer(0)]], device float* to [[buffer(1)]],
                      constant uint* v [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint width = v[0];
    if (at.x >= width) {
        return;
    }
    to[at.y * v[1] + v[2] + at.x] = from[at.y * width + at.x];
}

kernel void compact_rows(device float* rows [[buffer(0)]], device const uint* path [[buffer(1)]],
                         constant uint* v [[buffer(2)]], uint c [[thread_position_in_grid]]) {
    if (c >= v[1]) {
        return;
    }
    for (uint d = 0; d < v[0]; d++) {
        rows[ulong(d) * v[1] + c] = rows[ulong(path[d]) * v[1] + c];
    }
}
