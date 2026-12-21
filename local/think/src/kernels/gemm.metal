#include <metal_simdgroup_matrix>

constant uint TILE_ROWS = 32;
constant uint TILE_OUTS = 64;
constant uint TILE_K = 32;

struct Tile {
    uint format;
    uint columns;
    uint outputs;
    uint count;
    uint row_bytes;
    uint x_stride;
    uint y_stride;
    uint mode;
    uint expert_bytes;
    uint per_row;
    uint skip;
};

inline void weights_tile(device const uchar* base, uint format, uint row_bytes, uint columns, uint outputs,
                         uint first, uint kc, uint t, threadgroup float* to) {
    if (t >= TILE_OUTS) {
        return;
    }
    uint output = first + t;
    float w[32];
    if (output < outputs) {
        chunk(base + ulong(output) * row_bytes, format, kc, columns, w);
    } else {
        for (uint l = 0; l < 32; l++) {
            w[l] = 0.0f;
        }
    }
    for (uint l = 0; l < 32; l++) {
        to[l * TILE_OUTS + t] = w[l];
    }
}

inline void rows_tile(device const float* x, uint x_stride, thread const uint* rows, uint valid, uint kc,
                      uint t, threadgroup float* to) {
    if (t < TILE_OUTS) {
        return;
    }
    uint at = t - TILE_OUTS;
    uint row = at / 2;
    uint half_ = at % 2;
    for (uint l = 0; l < 16; l++) {
        uint k = half_ * 16 + l;
        to[row * TILE_K + k] = row < valid ? x[ulong(rows[row]) * x_stride + kc * 32 + k] : 0.0f;
    }
}

inline void multiply(threadgroup const float* xs, threadgroup const float* ws, uint group,
                     thread simdgroup_float8x8* acc) {
    for (uint kk = 0; kk < 4; kk++) {
        simdgroup_float8x8 b0;
        simdgroup_float8x8 b1;
        simdgroup_load(b0, ws + kk * 8 * TILE_OUTS + group * 16, TILE_OUTS);
        simdgroup_load(b1, ws + kk * 8 * TILE_OUTS + group * 16 + 8, TILE_OUTS);
        for (uint i = 0; i < 4; i++) {
            simdgroup_float8x8 a;
            simdgroup_load(a, xs + i * 8 * TILE_K + kk * 8, TILE_K);
            simdgroup_multiply_accumulate(acc[i * 2], a, b0, acc[i * 2]);
            simdgroup_multiply_accumulate(acc[i * 2 + 1], a, b1, acc[i * 2 + 1]);
        }
    }
}

inline void kept(thread simdgroup_float8x8* acc, uint group, threadgroup float* cs) {
    for (uint i = 0; i < 4; i++) {
        simdgroup_store(acc[i * 2], cs + i * 8 * TILE_OUTS + group * 16, TILE_OUTS);
        simdgroup_store(acc[i * 2 + 1], cs + i * 8 * TILE_OUTS + group * 16 + 8, TILE_OUTS);
    }
}

kernel void gemm(device const uchar* weights [[buffer(0)]], device const float* x [[buffer(1)]],
                 device float* y [[buffer(2)]], constant Tile& s [[buffer(3)]],
                 uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                 uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float xs[TILE_ROWS * TILE_K];
    threadgroup float ws[TILE_K * TILE_OUTS];
    uint first = at.x * TILE_OUTS;
    uint start = at.y * TILE_ROWS;
    uint valid = min(TILE_ROWS, s.count - start);
    uint rows[TILE_ROWS];
    for (uint r = 0; r < TILE_ROWS; r++) {
        rows[r] = s.skip + start + r;
    }
    simdgroup_float8x8 acc[8];
    for (uint i = 0; i < 8; i++) {
        acc[i] = simdgroup_float8x8(0.0f);
    }
    for (uint kc = 0; kc < s.columns / TILE_K; kc++) {
        weights_tile(weights, s.format, s.row_bytes, s.columns, s.outputs, first, kc, t, ws);
        rows_tile(x, s.x_stride, rows, valid, kc, t, xs);
        threadgroup_barrier(mem_flags::mem_threadgroup);
        multiply(xs, ws, group, acc);
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }
    kept(acc, group, ws);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint i = t; i < TILE_ROWS * TILE_OUTS; i += 128) {
        uint row = i / TILE_OUTS;
        uint output = first + i % TILE_OUTS;
        if (row < valid && output < s.outputs) {
            y[ulong(start + row) * s.y_stride + output] = finish(ws[i], s.mode);
        }
    }
}


kernel void experts_combine(device const float* ys [[buffer(0)]], device const float* shares [[buffer(1)]],
                            device const float* logits [[buffer(2)]], device float* out [[buffer(3)]],
                            constant uint* v [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint d = at.x;
    uint row = at.y;
    if (d >= 2048 || row >= v[0]) {
        return;
    }
    float sum = 0.0f;
    for (uint r = 0; r < CHOSEN; r++) {
        sum += shares[row * CHOSEN + r] * ys[ulong(row * SLOTS + r) * 2048 + d];
    }
    sum += sig(logits[row * ROUTED + EXPERTS]) * ys[ulong(row * SLOTS + CHOSEN) * 2048 + d];
    out[row * 2048 + d] = bf(sum);
}
