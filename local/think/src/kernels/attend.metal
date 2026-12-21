constant uint HEAD = 256;
constant uint HEADS = 16;
constant uint SHARED = 2;
constant uint TURNED = 32;

inline float head_norm(float value, float weight, threadgroup float* room, uint lane, uint group) {
    float total = group_sum(value * value, room, lane, group, 8);
    return bf(value * rsqrt(total / float(HEAD) + 1e-6f) * weight);
}

inline float turned(float value, uint d, uint position, constant float* angles, threadgroup float* side) {
    side[d] = value;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (d >= 2 * TURNED) {
        return value;
    }
    uint p = d % TURNED;
    float angle = float(position) * angles[p];
    float c = cos(angle);
    float s = sin(angle);
    if (d < TURNED) {
        return bf(value * c - side[d + TURNED] * s);
    }
    return bf(value * c + side[d - TURNED] * s);
}

inline void stored(float value, threadgroup float* room, uint lane, uint group, uint d,
                   device char* codes, device float* scales) {
    float most = simd_max(fabs(value));
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (lane == 0) {
        room[group] = most;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float top = 0.0f;
    for (uint i = 0; i < 8; i++) {
        top = max(top, room[i]);
    }
    float code = top == 0.0f ? 0.0f : clamp(rint(value * 127.0f / top), -127.0f, 127.0f);
    codes[d] = char(code);
    if (d == 0) {
        scales[0] = top / 127.0f;
    }
}

struct Place {
    uint first;
    uint capacity;
    uint tree;
};

constant uint NO_PARENT = 0xFFFFFFFFu;

kernel void attend_prepare(device const float* qg [[buffer(0)]], device const float* k [[buffer(1)]],
                           device const float* v [[buffer(2)]], device const float* q_norm [[buffer(3)]],
                           device const float* k_norm [[buffer(4)]], constant float* angles [[buffer(5)]],
                           device float* q [[buffer(6)]], device char* codes [[buffer(7)]],
                           device float* scales [[buffer(8)]], device const uint* tree [[buffer(9)]],
                           constant Place& at_ [[buffer(10)]], uint2 at [[threadgroup_position_in_grid]], uint d [[thread_index_in_threadgroup]],
                           uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8];
    threadgroup float side[HEAD];
    uint head = at.x;
    uint row = at.y;
    uint position = at_.first + (at_.tree != 0 ? tree[row * 4 + 1] : row);
    if (head < HEADS) {
        float value = qg[row * HEADS * HEAD * 2 + head * HEAD * 2 + d];
        float n = head_norm(value, q_norm[d], room, lane, group);
        q[(row * HEADS + head) * HEAD + d] = turned(n, d, position, angles, side);
        return;
    }
    uint kv = (head - HEADS) % SHARED;
    bool keys = head - HEADS < SHARED;
    ulong slot = ulong(at_.first + row) * SHARED + kv;
    device char* to = codes + (keys ? 0 : ulong(at_.capacity) * SHARED * HEAD) + slot * HEAD;
    device float* scale = scales + (keys ? 0 : ulong(at_.capacity) * SHARED) + slot;
    if (keys) {
        float value = k[row * SHARED * HEAD + kv * HEAD + d];
        float n = head_norm(value, k_norm[d], room, lane, group);
        stored(turned(n, d, position, angles, side), room, lane, group, d, to, scale);
    } else {
        stored(v[row * SHARED * HEAD + kv * HEAD + d], room, lane, group, d, to, scale);
    }
}

kernel void attend(device const float* q [[buffer(0)]], device const char* codes [[buffer(1)]],
                   device const float* scales [[buffer(2)]], device const float* qg [[buffer(3)]],
                   device float* out [[buffer(4)]], device const uint* tree [[buffer(5)]],
                   constant Place& at_ [[buffer(6)]],
                   uint2 at [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]],
                   uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float tops[16];
    threadgroup float totals[16];
    threadgroup float accs[16][HEAD];
    uint head = at.x;
    uint row = at.y;
    uint position = at_.first + row;
    uint kv = head / (HEADS / SHARED);
    device const float* qr = q + (row * HEADS + head) * HEAD + lane * 8;
    float query[8];
    for (uint i = 0; i < 8; i++) {
        query[i] = qr[i];
    }
    device const char* values = codes + ulong(at_.capacity) * SHARED * HEAD;
    device const float* value_scales = scales + ulong(at_.capacity) * SHARED;
    float most = -INFINITY;
    float total = 0.0f;
    float acc[8] = {0, 0, 0, 0, 0, 0, 0, 0};
    uint mask = at_.tree != 0 ? tree[row * 4 + 2] : 0u;
    for (uint j = group; j <= position; j += 16) {
        if (at_.tree != 0 && j >= at_.first && ((mask >> (j - at_.first)) & 1u) == 0) {
            continue;
        }
        ulong slot = ulong(j) * SHARED + kv;
        device const char* key = codes + slot * HEAD + lane * 8;
        float part = 0.0f;
        for (uint i = 0; i < 8; i++) {
            part = fma(query[i], float(key[i]), part);
        }
        float score = simd_sum(part) * scales[slot] * 0.0625f;
        float top = max(most, score);
        float fix = fast::exp(most - top);
        float p = fast::exp(score - top);
        total = total * fix + p;
        float weight = bf(p * value_scales[slot]);
        device const char* value = values + slot * HEAD + lane * 8;
        for (uint i = 0; i < 8; i++) {
            acc[i] = fma(weight, float(value[i]), acc[i] * fix);
        }
        most = top;
    }
    for (uint i = 0; i < 8; i++) {
        accs[group][lane * 8 + i] = acc[i];
    }
    if (lane == 0) {
        tops[group] = most;
        totals[group] = total;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (group != 0) {
        return;
    }
    float high = tops[0];
    for (uint g = 1; g < 16; g++) {
        high = max(high, tops[g]);
    }
    total = 0.0f;
    for (uint i = 0; i < 8; i++) {
        acc[i] = 0.0f;
    }
    for (uint g = 0; g < 16; g++) {
        float fix = tops[g] == -INFINITY ? 0.0f : fast::exp(tops[g] - high);
        total += totals[g] * fix;
        for (uint i = 0; i < 8; i++) {
            acc[i] += accs[g][lane * 8 + i] * fix;
        }
    }
    device const float* gate = qg + row * HEADS * HEAD * 2 + head * HEAD * 2 + HEAD + lane * 8;
    device float* to = out + (row * HEADS + head) * HEAD + lane * 8;
    for (uint i = 0; i < 8; i++) {
        float o = bf(acc[i] / total);
        to[i] = bf(o * sig(gate[i]));
    }
}

kernel void attend_move(device char* codes [[buffer(0)]], device float* scales [[buffer(1)]],
                        device const uint* path [[buffer(2)]], constant uint* v [[buffer(3)]],
                        uint c [[thread_position_in_grid]]) {
    uint width = SHARED * HEAD;
    if (c >= width) {
        return;
    }
    ulong values = ulong(v[2]) * width;
    ulong value_scales = ulong(v[2]) * SHARED;
    for (uint d = 0; d < v[1]; d++) {
        ulong from = v[0] + path[d];
        ulong to = v[0] + d;
        if (from == to) {
            continue;
        }
        codes[to * width + c] = codes[from * width + c];
        codes[values + to * width + c] = codes[values + from * width + c];
        if (c < SHARED) {
            scales[to * SHARED + c] = scales[from * SHARED + c];
            scales[value_scales + to * SHARED + c] = scales[value_scales + from * SHARED + c];
        }
    }
}
