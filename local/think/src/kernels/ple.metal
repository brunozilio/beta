constant uint PLE_WIDTH = 2048;
constant uint PLE_STREAMS = 4;
constant uint REACH = 9;

kernel void ple_gate(device const float* keys [[buffer(0)]], device const float* value [[buffer(1)]],
                     device const float* x [[buffer(2)]], device const float* norm_key [[buffer(3)]],
                     device const float* norm_query [[buffer(4)]], device const float* norm_conv [[buffer(5)]],
                     device float* gated [[buffer(6)]], device float* history [[buffer(7)]],
                     uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                     uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8];
    uint s = at.x;
    uint row = at.y;
    device const float* kr = keys + row * PLE_WIDTH * PLE_STREAMS + s * PLE_WIDTH;
    device const float* xr = x + row * PLE_WIDTH * PLE_STREAMS + s * PLE_WIDTH;
    device const float* vr = value + row * PLE_WIDTH;
    float kk = 0.0f;
    float xx = 0.0f;
    float vv = 0.0f;
    for (uint d = t; d < PLE_WIDTH; d += 256) {
        kk += kr[d] * kr[d];
        xx += xr[d] * xr[d];
        vv += vr[d] * vr[d];
    }
    float ks = rsqrt(group_sum(kk, room, lane, group, 8) / float(PLE_WIDTH) + 1e-6f);
    float qs = rsqrt(group_sum(xx, room, lane, group, 8) / float(PLE_WIDTH) + 1e-6f);
    float mean = group_sum(vv, room, lane, group, 8) / float(PLE_WIDTH);
    float part = 0.0f;
    for (uint d = t; d < PLE_WIDTH; d += 256) {
        uint c = s * PLE_WIDTH + d;
        part += (kr[d] * ks * norm_key[c]) * (xr[d] * qs * norm_query[c]);
    }
    float score = group_sum(part, room, lane, group, 8) / sqrt(float(PLE_WIDTH));
    float g = sig(sign(score) * sqrt(max(fabs(score), 1e-6f)));
    float r = rsqrt(g * g * mean + 1e-6f);
    for (uint d = t; d < PLE_WIDTH; d += 256) {
        uint c = s * PLE_WIDTH + d;
        float gv = vr[d] * g;
        gated[row * PLE_WIDTH * PLE_STREAMS + c] = gv;
        history[(REACH + row) * PLE_WIDTH * PLE_STREAMS + c] = bf(gv * r * norm_conv[c]);
    }
}

inline uint back(uint t, uint distance, device const uint* tree, uint branched) {
    if (branched == 0) {
        return REACH + t - distance;
    }
    uint at = t;
    uint left = distance;
    while (left > 0 && tree[at * 4] != 0xFFFFFFFFu) {
        at = tree[at * 4];
        left--;
    }
    return REACH + at - left;
}

kernel void ple_conv(device float* x [[buffer(0)]], device const float* gated [[buffer(1)]],
                     device float* history [[buffer(2)]], device const float* taps [[buffer(3)]],
                     device const uint* tree [[buffer(4)]], constant uint* v [[buffer(5)]],
                     uint c [[thread_position_in_grid]]) {
    uint wide = PLE_WIDTH * PLE_STREAMS;
    if (c >= wide) {
        return;
    }
    uint rows = v[0];
    for (uint t = 0; t < rows; t++) {
        float sum = 0.0f;
        for (uint k = 0; k < 4; k++) {
            sum += taps[c * 4 + k] * history[back(t, (3 - k) * 3, tree, v[2]) * wide + c];
        }
        x[t * wide + c] += gated[t * wide + c] + silu(sum);
    }
    uint shift = v[1];
    for (uint i = 0; i < REACH && shift != 0; i++) {
        history[i * wide + c] = history[(shift + i) * wide + c];
    }
}

kernel void ple_shift(device float* history [[buffer(0)]], device const uint* path [[buffer(1)]],
                      constant uint* v [[buffer(2)]], uint c [[thread_position_in_grid]]) {
    uint wide = PLE_WIDTH * PLE_STREAMS;
    if (c >= wide) {
        return;
    }
    for (uint d = 0; d < v[0] && v[1] != 0; d++) {
        history[(REACH + d) * wide + c] = history[(REACH + path[d]) * wide + c];
    }
    for (uint i = 0; i < REACH; i++) {
        history[i * wide + c] = history[(v[0] + i) * wide + c];
    }
}
