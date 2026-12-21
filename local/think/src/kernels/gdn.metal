constant uint KEYS = 16;
constant uint VALUES = 32;
constant uint DIM = 128;
constant uint CHANNELS = 8192;
constant uint PACKED = 12288;

kernel void gdn_conv(device const float* packed [[buffer(0)]], device const float* taps [[buffer(1)]],
                     device float* state [[buffer(2)]], device float* out [[buffer(3)]],
                     constant uint* v [[buffer(4)]], uint c [[thread_position_in_grid]]) {
    if (c >= CHANNELS) {
        return;
    }
    uint rows = v[0];
    float a = state[c];
    float b = state[CHANNELS + c];
    float d = state[2 * CHANNELS + c];
    for (uint t = 0; t < rows; t++) {
        float now = packed[t * PACKED + c];
        float acc = a * taps[c * 4];
        acc = fma(b, taps[c * 4 + 1], acc);
        acc = fma(d, taps[c * 4 + 2], acc);
        acc = fma(now, taps[c * 4 + 3], acc);
        out[t * CHANNELS + c] = bf(silu(bf(acc)));
        a = b;
        b = d;
        d = now;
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

kernel void gdn_gates(device const float* ba [[buffer(0)]], device const float* bias [[buffer(1)]],
                      device const float* a [[buffer(2)]], device float* gates [[buffer(3)]],
                      constant uint* v [[buffer(4)]], uint2 at [[thread_position_in_grid]]) {
    uint h = at.x;
    uint row = at.y;
    if (h >= VALUES || row >= v[0]) {
        return;
    }
    float beta = bf(sig(ba[row * 64 + h]));
    float x = bf(ba[row * 64 + 32 + h] + bias[h]);
    float sp = bf(max(x, 0.0f) + log2(1.0f + exp2(-1.442695041f * fabs(x))) * 0.6931471806f);
    gates[(row * VALUES + h) * 2] = beta;
    gates[(row * VALUES + h) * 2 + 1] = fast::exp(a[h] * sp);
}

kernel void gdn_delta(device const float* conv [[buffer(0)]], device const float* q [[buffer(1)]],
                      device const float* k [[buffer(2)]], device const float* gates [[buffer(3)]],
                      device float* state [[buffer(4)]], device float* out [[buffer(5)]],
                      constant uint* v [[buffer(6)]], uint2 at [[threadgroup_position_in_grid]],
                      uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    uint h = at.y;
    uint i = at.x * 8 + group;
    uint kh = h % KEYS;
    device float* s = state + (h * DIM + i) * DIM + lane * 4;
    float4 row = float4(s[0], s[1], s[2], s[3]);
    for (uint t = 0; t < v[0]; t++) {
        device const float* kt = k + t * KEYS * DIM + kh * DIM + lane * 4;
        device const float* qt = q + t * KEYS * DIM + kh * DIM + lane * 4;
        float4 kv = float4(kt[0], kt[1], kt[2], kt[3]);
        float4 qv = float4(qt[0], qt[1], qt[2], qt[3]);
        float beta = gates[(t * VALUES + h) * 2];
        float decay = gates[(t * VALUES + h) * 2 + 1];
        float value = conv[t * CHANNELS + 4096 + h * DIM + i];
        float old = simd_sum(dot(row, kv));
        float delta = fma(-decay, old, value) * beta;
        row = fma(row, float4(decay), kv * delta);
        float o = simd_sum(dot(row, qv));
        if (lane == 0) {
            out[t * VALUES * DIM + h * DIM + i] = bf(o);
        }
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
