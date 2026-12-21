constant float FOUR[16] = {-127, -104, -83, -65, -49, -35, -22, -10, 1, 13, 25, 38, 53, 69, 89, 113};

enum Format : uint { F32 = 0, F16 = 1, BF16 = 2, Q8 = 3, Q4K = 4, Q5K = 5, Q6K = 6, IQ4NL = 7, IQ4XS = 8, Q8P = 9, AF4 = 10 };

inline void k_scale(device const uchar* s, uint j, thread uint& sc, thread uint& m) {
    if (j < 4) {
        sc = s[j] & 63;
        m = s[j + 4] & 63;
    } else {
        sc = (s[j + 4] & 15) | ((s[j - 4] >> 6) << 4);
        m = (s[j + 4] >> 4) | ((s[j] >> 6) << 4);
    }
}

inline void chunk_k(device const uchar* row, uint c, bool five, thread float* w) {
    uint stride = five ? 176 : 144;
    device const uchar* b = row + (c / 8) * stride;
    uint j = c % 8;
    uint sc, m;
    k_scale(b + 4, j, sc, m);
    float scale = float(load_half(b)) * float(sc);
    float low = float(load_half(b + 2)) * float(m);
    device const uint4* qs = (device const uint4*)(b + (five ? 48 : 16) + 32 * (j / 2));
    device const uint4* qh = (device const uint4*)(b + 16);
    uint shift = (j % 2) * 4;
    for (uint half_ = 0; half_ < 2; half_++) {
        uint4 codes = qs[half_];
        uint4 highs = five ? qh[half_] : uint4(0);
        for (uint word = 0; word < 4; word++) {
            for (uint byte = 0; byte < 4; byte++) {
                uint q = (codes[word] >> (8 * byte + shift)) & 15;
                q |= ((highs[word] >> (8 * byte + j)) & 1) << 4;
                w[half_ * 16 + word * 4 + byte] = float(half(fma(float(q), scale, -low)));
            }
        }
    }
}

inline void chunk_six(device const uchar* row, uint c, thread float* w) {
    device const uchar* b = row + (c / 8) * 210;
    uint j = c % 8;
    uint n = j / 4;
    uint part = j % 4;
    device const uchar* ql = b + 64 * n + (part & 1) * 32;
    device const uchar* qh = b + 128 + 32 * n;
    device const char* sc = (device const char*)(b + 192) + 8 * n + 2 * part;
    float d = float(load_half(b + 208));
    uint low = part >= 2 ? 4 : 0;
    for (uint l = 0; l < 32; l++) {
        int q = int(((ql[l] >> low) & 15) | (((qh[l] >> (2 * part)) & 3) << 4)) - 32;
        float s = d * float(sc[l / 16]);
        w[l] = float(half(float(q) * s));
    }
}

inline void chunk_xs(device const uchar* row, uint c, thread float* w) {
    device const uchar* b = row + (c / 8) * 136;
    uint ib = c % 8;
    uint high = uint(b[2]) | (uint(b[3]) << 8);
    uint ls = ((b[4 + ib / 2] >> (4 * (ib % 2))) & 15) | (((high >> (2 * ib)) & 3) << 4);
    float s = float(load_half(b)) * float(int(ls) - 32);
    device const uchar* qs = b + 8 + 16 * ib;
    for (uint j = 0; j < 16; j++) {
        w[j] = float(half(FOUR[qs[j] & 15] * s));
        w[j + 16] = float(half(FOUR[qs[j] >> 4] * s));
    }
}

inline void chunk(device const uchar* row, uint format, uint c, uint columns, thread float* w) {
    if (format == AF4) {
        device const uchar* meta = row + (c / 2) * 4;
        float scale = load_bf16(meta);
        float offset = load_bf16(meta + 2);
        device const uchar* codes = row + columns / 16 + c * 16;
        for (uint j = 0; j < 16; j++) {
            uchar b = codes[j];
            w[2 * j] = float(half(fma(float(b & 15), scale, offset)));
            w[2 * j + 1] = float(half(fma(float(b >> 4), scale, offset)));
        }
    } else if (format == Q8P) {
        device const char4* codes = (device const char4*)(row + columns / 16 + 32 * c);
        half d = ((device const half*)row)[c];
        for (uint l = 0; l < 8; l++) {
            half4 q = half4(codes[l]);
            w[4 * l] = float(d * q.x);
            w[4 * l + 1] = float(d * q.y);
            w[4 * l + 2] = float(d * q.z);
            w[4 * l + 3] = float(d * q.w);
        }
    } else if (format == Q8) {
        device const ushort* b = (device const ushort*)(row + c * 34);
        half d = as_type<half>(b[0]);
        for (uint l = 0; l < 16; l++) {
            ushort pair = b[1 + l];
            w[2 * l] = float(d * half(char(pair & 255)));
            w[2 * l + 1] = float(d * half(char(pair >> 8)));
        }
    } else if (format == Q4K || format == Q5K) {
        chunk_k(row, c, format == Q5K, w);
    } else if (format == Q6K) {
        chunk_six(row, c, w);
    } else if (format == IQ4XS) {
        chunk_xs(row, c, w);
    } else if (format == IQ4NL) {
        device const uchar* b = row + c * 18;
        half d = load_half(b);
        for (uint j = 0; j < 16; j++) {
            w[j] = float(half(FOUR[b[2 + j] & 15]) * d);
            w[j + 16] = float(half(FOUR[b[2 + j] >> 4]) * d);
        }
    } else if (format == BF16) {
        for (uint l = 0; l < 32; l++) {
            w[l] = float(half(load_bf16(row + (c * 32 + l) * 2)));
        }
    } else if (format == F16) {
        for (uint l = 0; l < 32; l++) {
            w[l] = float(load_half(row + (c * 32 + l) * 2));
        }
    } else {
        device const float4* f = (device const float4*)(row + c * 128);
        for (uint l = 0; l < 8; l++) {
            float4 four = f[l];
            w[4 * l] = four.x;
            w[4 * l + 1] = four.y;
            w[4 * l + 2] = four.z;
            w[4 * l + 3] = four.w;
        }
    }
}

inline float finish(float y, uint mode) {
    if (mode == 1) {
        return y;
    }
    if (mode == 2) {
        return bf(silu(bf(y) / 4.0f));
    }
    return bf(y);
}

struct Shape {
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

inline void dot_rows(device const uchar* row, constant Shape& s, device const float* x, uint rows, uint lane, thread float* acc) {
    float w[32];
    for (uint c = lane; c < s.columns / 32; c += 32) {
        chunk(row, s.format, c, s.columns, w);
        for (uint r = 0; r < 8; r++) {
            if (r >= rows) {
                break;
            }
            device const float4* xr = (device const float4*)(x + r * s.x_stride + c * 32);
            float sum = 0.0f;
            for (uint l = 0; l < 8; l++) {
                float4 v = xr[l];
                sum = fma(w[4 * l], v.x, sum);
                sum = fma(w[4 * l + 1], v.y, sum);
                sum = fma(w[4 * l + 2], v.z, sum);
                sum = fma(w[4 * l + 3], v.w, sum);
            }
            acc[r] += sum;
        }
    }
}

kernel void linear(device const uchar* weights [[buffer(0)]], device const float* x [[buffer(1)]],
                   device float* y [[buffer(2)]], constant Shape& s [[buffer(3)]],
                   uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]],
                   uint group [[simdgroup_index_in_threadgroup]]) {
    uint output = at.x * 8 + group;
    uint first = at.y * 8;
    if (output >= s.outputs || first >= s.count) {
        return;
    }
    uint rows = min(8u, s.count - first);
    float acc[8] = {0, 0, 0, 0, 0, 0, 0, 0};
    dot_rows(weights + ulong(output) * s.row_bytes, s, x + (s.skip + first) * s.x_stride, rows, lane, acc);
    for (uint r = 0; r < 8; r++) {
        if (r >= rows) {
            break;
        }
        float total = simd_sum(acc[r]);
        if (lane == 0) {
            y[(first + r) * s.y_stride + output] = finish(total, s.mode);
        }
    }
}


kernel void linear_floats_held(device const uchar* weights [[buffer(0)]], device const float* x [[buffer(1)]],
                               device float* y [[buffer(2)]], constant Shape& s [[buffer(3)]],
                               uint at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                               uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8][8][16];
    uint base = at * 8;
    float4 w[8][2];
    for (uint o = 0; o < 8; o++) {
        device const float4* row = (device const float4*)(weights + ulong(min(base + o, s.outputs - 1)) * s.row_bytes);
        w[o][0] = row[t];
        w[o][1] = row[t + 256];
    }
    device const float* xs = x + ulong(s.skip) * s.x_stride;
    for (uint r = 0; r < s.count; r++) {
        device const float4* xr = (device const float4*)(xs + r * s.x_stride);
        float4 a = xr[t];
        float4 b = xr[t + 256];
        for (uint o = 0; o < 8; o++) {
            float total = simd_sum(dot(w[o][0], a) + dot(w[o][1], b));
            if (lane == 0) {
                room[group][o][r] = total;
            }
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint o = t / 16;
    uint r = t % 16;
    if (t < 128 && r < s.count && base + o < s.outputs) {
        float total = 0.0f;
        for (uint g = 0; g < 8; g++) {
            total += room[g][o][r];
        }
        y[ulong(r) * s.y_stride + base + o] = finish(total, s.mode);
    }
}

kernel void linear_floats(device const uchar* weights [[buffer(0)]], device const float* x [[buffer(1)]],
                          device float* y [[buffer(2)]], constant Shape& s [[buffer(3)]],
                          uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                          uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8][8];
    uint output = at.x;
    uint first = at.y * 8;
    uint rows = min(8u, s.count - first);
    device const uchar* row = weights + ulong(output) * s.row_bytes;
    device const float* xs = x + ulong(s.skip + first) * s.x_stride;
    float acc[8] = {0, 0, 0, 0, 0, 0, 0, 0};
    for (uint c = t; c < s.columns / 4; c += 256) {
        float4 wv = ((device const float4*)row)[c];
        for (uint r = 0; r < rows; r++) {
            float4 xv = ((device const float4*)(xs + r * s.x_stride))[c];
            float part = fma(wv.x, xv.x, acc[r]);
            part = fma(wv.y, xv.y, part);
            part = fma(wv.z, xv.z, part);
            acc[r] = fma(wv.w, xv.w, part);
        }
    }
    for (uint r = 0; r < 8; r++) {
        float total = simd_sum(acc[r]);
        if (lane == 0) {
            room[group][r] = total;
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (t < rows) {
        float total = 0.0f;
        for (uint g = 0; g < 8; g++) {
            total += room[g][t];
        }
        y[ulong(first + t) * s.y_stride + output] = finish(total, s.mode);
    }
}
