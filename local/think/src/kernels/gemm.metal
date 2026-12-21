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

struct Grouped {
    uint format;
    uint row_bytes;
    uint expert_bytes;
    uint shared_format;
    uint shared_row_bytes;
    uint count;
    uint columns;
    uint outputs;
};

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
            tile += (counts[i] + TILE_ROWS - 1) / TILE_ROWS;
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
    for (uint first = 0; first < mine; first += TILE_ROWS) {
        tiles[1 + tile * 3] = e;
        tiles[1 + tile * 3 + 1] = starts[e] + first;
        tiles[1 + tile * 3 + 2] = min(TILE_ROWS, mine - first);
        tile += 1;
    }
}

inline device const uchar* expert_base(device const uchar* routed, device const uchar* shared, uint expert,
                                       constant Grouped& g, thread uint& format, thread uint& row_bytes) {
    if (expert < EXPERTS) {
        format = g.format;
        row_bytes = g.row_bytes;
        return routed + ulong(expert) * g.expert_bytes;
    }
    format = g.shared_format;
    row_bytes = g.shared_row_bytes;
    return shared;
}

kernel void experts_gemm_up(device const uchar* gate [[buffer(0)]], device const uchar* up [[buffer(1)]],
                            device const uchar* shared_gate [[buffer(2)]], device const uchar* shared_up [[buffer(3)]],
                            device const float* h [[buffer(4)]], device const uint* list [[buffer(5)]],
                            device const uint* tiles [[buffer(6)]], device float* act [[buffer(7)]],
                            constant Grouped& g [[buffer(8)]], uint2 at [[threadgroup_position_in_grid]],
                            uint t [[thread_index_in_threadgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    if (at.y >= tiles[0]) {
        return;
    }
    threadgroup float xs[TILE_ROWS * TILE_K];
    threadgroup float wg[TILE_K * TILE_OUTS];
    threadgroup float wu[TILE_K * TILE_OUTS];
    uint expert = tiles[1 + at.y * 3];
    uint start = tiles[1 + at.y * 3 + 1];
    uint valid = tiles[1 + at.y * 3 + 2];
    uint first = at.x * TILE_OUTS;
    uint rows[TILE_ROWS];
    for (uint r = 0; r < TILE_ROWS; r++) {
        rows[r] = r < valid ? list[start + r] / SLOTS : 0;
    }
    uint format;
    uint row_bytes;
    device const uchar* gate_base = expert_base(gate, shared_gate, expert, g, format, row_bytes);
    device const uchar* up_base = expert_base(up, shared_up, expert, g, format, row_bytes);
    simdgroup_float8x8 ag[8];
    simdgroup_float8x8 au[8];
    for (uint i = 0; i < 8; i++) {
        ag[i] = simdgroup_float8x8(0.0f);
        au[i] = simdgroup_float8x8(0.0f);
    }
    for (uint kc = 0; kc < g.columns / TILE_K; kc++) {
        weights_tile(gate_base, format, row_bytes, g.columns, g.outputs, first, kc, t, wg);
        weights_tile(up_base, format, row_bytes, g.columns, g.outputs, first, kc, t, wu);
        rows_tile(h, g.columns, rows, valid, kc, t, xs);
        threadgroup_barrier(mem_flags::mem_threadgroup);
        multiply(xs, wg, group, ag);
        multiply(xs, wu, group, au);
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }
    kept(ag, group, wg);
    kept(au, group, wu);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint i = t; i < TILE_ROWS * TILE_OUTS; i += 128) {
        uint row = i / TILE_OUTS;
        uint j = first + i % TILE_OUTS;
        if (row < valid) {
            act[ulong(list[start + row]) * INNER + j] = bf(bf(wu[i]) * silu(bf(wg[i])));
        }
    }
}

kernel void experts_gemm_down(device const uchar* down [[buffer(0)]], device const uchar* shared_down [[buffer(1)]],
                              device const float* act [[buffer(2)]], device const uint* list [[buffer(3)]],
                              device const uint* tiles [[buffer(4)]], device float* ys [[buffer(5)]],
                              constant Grouped& g [[buffer(6)]], uint2 at [[threadgroup_position_in_grid]],
                              uint t [[thread_index_in_threadgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    if (at.y >= tiles[0]) {
        return;
    }
    threadgroup float xs[TILE_ROWS * TILE_K];
    threadgroup float ws[TILE_K * TILE_OUTS];
    uint expert = tiles[1 + at.y * 3];
    uint start = tiles[1 + at.y * 3 + 1];
    uint valid = tiles[1 + at.y * 3 + 2];
    uint first = at.x * TILE_OUTS;
    uint rows[TILE_ROWS];
    for (uint r = 0; r < TILE_ROWS; r++) {
        rows[r] = r < valid ? list[start + r] : 0;
    }
    uint format;
    uint row_bytes;
    device const uchar* base = expert_base(down, shared_down, expert, g, format, row_bytes);
    simdgroup_float8x8 acc[8];
    for (uint i = 0; i < 8; i++) {
        acc[i] = simdgroup_float8x8(0.0f);
    }
    for (uint kc = 0; kc < g.columns / TILE_K; kc++) {
        weights_tile(base, format, row_bytes, g.columns, g.outputs, first, kc, t, ws);
        rows_tile(act, g.columns, rows, valid, kc, t, xs);
        threadgroup_barrier(mem_flags::mem_threadgroup);
        multiply(xs, ws, group, acc);
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }
    kept(acc, group, ws);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint i = t; i < TILE_ROWS * TILE_OUTS; i += 128) {
        uint row = i / TILE_OUTS;
        if (row < valid) {
            ys[ulong(list[start + row]) * 2048 + first + i % TILE_OUTS] = bf(ws[i]);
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
