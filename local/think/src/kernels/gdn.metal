constant uint KEYS = 16;
constant uint VALUES = 32;
constant uint DIM = 128;
constant uint CHANNELS = 8192;
constant uint PACKED = 12352;
constant uint GATES = 12288;

constant uint NONE_ROW = 0xFFFFFFFFu;
constant uint BRANCHED = 1;
constant uint REPLAYED = 2;

inline float earlier(uint i, uint found, thread const float* near, float a, float b, float d) {
    if (i < found) {
        return near[i];
    }
    uint rest = i - found;
    return rest == 0 ? d : (rest == 1 ? b : a);
}

kernel void gdn_conv(device const float* packed [[buffer(0)]], device const float* taps [[buffer(1)]],
                     device float* state [[buffer(2)]], device float* out [[buffer(3)]],
                     device const uint* tree [[buffer(4)]], device const uint* path [[buffer(5)]],
                     device const float* before [[buffer(6)]], constant uint* v [[buffer(7)]],
                     uint c [[thread_position_in_grid]]) {
    if (c >= CHANNELS) {
        return;
    }
    uint rows = v[0];
    float a = state[c];
    float b = state[CHANNELS + c];
    float d = state[2 * CHANNELS + c];
    for (uint t = 0; t < v[3]; t++) {
        uint source = v[4] == REPLAYED ? path[t] : t;
        a = b;
        b = d;
        d = before[source * PACKED + c];
    }
    if (v[3] > 0) {
        state[c] = a;
        state[CHANNELS + c] = b;
        state[2 * CHANNELS + c] = d;
    }
    float t0 = taps[c * 4];
    float t1 = taps[c * 4 + 1];
    float t2 = taps[c * 4 + 2];
    float t3 = taps[c * 4 + 3];
    for (uint t = 0; t < rows; t++) {
        uint source = v[2] == REPLAYED ? path[t] : t;
        float now = packed[source * PACKED + c];
        float x0 = a;
        float x1 = b;
        float x2 = d;
        if (v[2] == BRANCHED) {
            float near[3];
            uint found = 0;
            for (uint p = tree[t * 4]; p != NONE_ROW && found < 3; p = tree[p * 4]) {
                near[found] = packed[p * PACKED + c];
                found++;
            }
            x2 = earlier(0, found, near, a, b, d);
            x1 = earlier(1, found, near, a, b, d);
            x0 = earlier(2, found, near, a, b, d);
        }
        float acc = x0 * t0;
        acc = fma(x1, t1, acc);
        acc = fma(x2, t2, acc);
        acc = fma(now, t3, acc);
        out[t * CHANNELS + c] = bf(silu(bf(acc)));
        if (v[2] != BRANCHED) {
            a = b;
            b = d;
            d = now;
        }
    }
    if (v[1] == 0) {
        return;
    }
    state[c] = a;
    state[CHANNELS + c] = b;
    state[2 * CHANNELS + c] = d;
}

kernel void gdn_keys(device const float* conv [[buffer(0)]], device float* q [[buffer(1)]],
                     device float* k [[buffer(2)]], uint2 at [[threadgroup_position_in_grid]],
                     uint t [[thread_index_in_threadgroup]], uint lane [[thread_index_in_simdgroup]],
                     uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[4];
    uint head = at.x % KEYS;
    uint which = at.x / KEYS;
    uint row = at.y;
    float value = conv[row * CHANNELS + which * 2048 + head * DIM + t];
    float total = group_sum(value * value, room, lane, group, 4);
    float r = rsqrt(total / float(DIM) + 1e-6f);
    float scaled = bf(value * r);
    device float* to = which == 0 ? q : k;
    float factor = which == 0 ? 0.0078125f : 0.08838834765f;
    to[row * KEYS * DIM + head * DIM + t] = bf(scaled * factor);
}

inline float2 gated(device const float* ba, float shift, float a) {
    float beta = bf(sig(ba[0]));
    float x = bf(ba[VALUES] + shift);
    float sp = bf(max(x, 0.0f) + log2(1.0f + exp2(-1.442695041f * fabs(x))) * 0.6931471806f);
    return float2(beta, fast::exp(a * sp));
}

kernel void gdn_delta(device const float* conv [[buffer(0)]], device const float* packed [[buffer(1)]],
                      device const float* bias [[buffer(2)]], device const float* decays [[buffer(3)]],
                      device float* state [[buffer(4)]], device float* out [[buffer(5)]],
                      device const uint* tree [[buffer(6)]], device const uint* path [[buffer(7)]],
                      device const float* q [[buffer(8)]], device const float* k [[buffer(9)]],
                      device const float* before_conv [[buffer(10)]], device const float2* before_gates [[buffer(11)]],
                      device const float* before_k [[buffer(12)]], device float2* gates [[buffer(13)]],
                      constant uint* v [[buffer(14)]],
                      uint2 at [[threadgroup_position_in_grid]],
                      uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float4 qs[16][32];
    threadgroup float4 ks[16][32];
    threadgroup float2 gs[16];
    uint h = at.y;
    uint i = at.x * 8 + group;
    uint kh = h % KEYS;
    device float* s = state + (h * DIM + i) * DIM + lane * 4;
    float4 start = float4(s[0], s[1], s[2], s[3]);
    float4 rows[16];
    float shift = bias[h];
    float a = decays[h];
    for (uint t = 0; t < v[3]; t++) {
        uint u = v[4] == REPLAYED ? path[t] : t;
        float4 kv = *(device const float4*)(before_k + u * KEYS * DIM + kh * DIM + lane * 4);
        float2 gate = before_gates[u * VALUES + h];
        float value = before_conv[u * CHANNELS + 4096 + h * DIM + i];
        float old = simd_sum(dot(start, kv));
        float delta = fma(-gate.y, old, value) * gate.x;
        start = fma(start, float4(gate.y), kv * delta);
    }
    if (v[3] > 0) {
        s[0] = start.x;
        s[1] = start.y;
        s[2] = start.z;
        s[3] = start.w;
    }
    float4 row = start;
    for (uint first = 0; first < v[0]; first += 16) {
        uint block = min(16u, v[0] - first);
        for (uint b = group; b < block; b += 8) {
            uint t = first + b;
            uint u = v[2] == REPLAYED ? path[t] : t;
            qs[b][lane] = *(device const float4*)(q + u * KEYS * DIM + kh * DIM + lane * 4);
            ks[b][lane] = *(device const float4*)(k + u * KEYS * DIM + kh * DIM + lane * 4);
            if (lane == 0) {
                gs[b] = gated(packed + u * PACKED + GATES + h, shift, a);
                if (at.x == 0) {
                    gates[u * VALUES + h] = gs[b];
                }
            }
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
        for (uint b = 0; b < block; b++) {
            uint t = first + b;
            uint u = v[2] == REPLAYED ? path[t] : t;
            if (v[2] == BRANCHED) {
                uint parent = tree[t * 4];
                row = parent == NONE_ROW ? start : rows[parent];
            }
            float4 kv = ks[b][lane];
            float2 gate = gs[b];
            float value = conv[u * CHANNELS + 4096 + h * DIM + i];
            float old = simd_sum(dot(row, kv));
            float delta = fma(-gate.y, old, value) * gate.x;
            row = fma(row, float4(gate.y), kv * delta);
            if (v[2] == BRANCHED) {
                rows[t] = row;
            }
            float o = simd_sum(dot(row, qs[b][lane]));
            if (lane == 0) {
                out[t * VALUES * DIM + h * DIM + i] = bf(o);
            }
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }
    if (v[1] == 0) {
        return;
    }
    s[0] = row.x;
    s[1] = row.y;
    s[2] = row.z;
    s[3] = row.w;
}

kernel void gdn_norm(device const float* o [[buffer(0)]], device const float* packed [[buffer(1)]],
                     device const float* norm [[buffer(2)]], device float* out [[buffer(3)]],
                     uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                     uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[4];
    uint h = at.x;
    uint row = at.y;
    uint c = row * VALUES * DIM + h * DIM + t;
    float value = o[c];
    float total = group_sum(value * value, room, lane, group, 4);
    float r = rsqrt(total / float(DIM) + 1e-6f);
    float n = bf(value * r * norm[t]);
    float z = packed[row * PACKED + 8192 + h * DIM + t];
    out[c] = bf(n * sig(z));
}
