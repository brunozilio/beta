constant uint DRAFT_WIDTH = 2048;
constant uint DRAFT_DYNAMIC = 512;
constant uint DRAFT_QKV = 2560;
constant uint DRAFT_HEADS = 16;
constant uint DRAFT_SHARED = 2;
constant uint DRAFT_DIM = 128;
constant uint DRAFT_WINDOW = 2048;

kernel void draft_norm(device const float* x [[buffer(0)]], device const float* w [[buffer(1)]],
                       device float* out [[buffer(2)]], constant uint* v [[buffer(3)]],
                       uint row [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                       uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[8];
    uint width = v[0];
    device const float* xr = x + (v[1] + row) * width;
    float part = 0.0f;
    for (uint d = t; d < width; d += 256) {
        part += xr[d] * xr[d];
    }
    float r = rsqrt(group_sum(part, room, lane, group, 8) / float(width) + 1e-6f);
    for (uint d = t; d < width; d += 256) {
        out[(v[1] + row) * width + d] = bf(xr[d] * r * w[d]);
    }
}

kernel void draft_conv(device const float* x [[buffer(0)]], device const float* dynamic [[buffer(1)]],
                       device const float* base [[buffer(2)]], device const float* residual [[buffer(3)]],
                       device float* out [[buffer(4)]], constant uint* v [[buffer(5)]],
                       uint2 at [[thread_position_in_grid]]) {
    uint c = at.x;
    uint r = at.y;
    uint g = c / 16;
    uint k = v[0];
    device const float* d = dynamic + r * DRAFT_DYNAMIC + k * 256;
    float value = x[r * DRAFT_WIDTH + c] * (base[(k * 2) * DRAFT_WIDTH + c] + d[g]);
    if (r > 0) {
        value += x[(r - 1) * DRAFT_WIDTH + c] * (base[(k * 2 + 1) * DRAFT_WIDTH + c] + d[128 + g]);
    }
    if (v[1] != 0) {
        value += residual[r * DRAFT_WIDTH + c];
    }
    out[r * DRAFT_WIDTH + c] = bf(value);
}

inline float draft_turn(float value, threadgroup float* normed, uint t, uint position, device const float* inverse) {
    uint i = t % 64;
    float angle = float(position) * inverse[i];
    float c = cos(angle);
    float s = sin(angle);
    if (t < 64) {
        return bf(value * c - normed[t + 64] * s);
    }
    return bf(value * c + normed[t - 64] * s);
}

kernel void draft_heads(device const float* qkv [[buffer(0)]], device const float* qn [[buffer(1)]],
                        device const float* kn [[buffer(2)]], device const float* inverse [[buffer(3)]],
                        device float* q [[buffer(4)]], device float* k [[buffer(5)]],
                        device float* values [[buffer(6)]], constant uint* v [[buffer(7)]],
                        uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                        uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[4];
    threadgroup float normed[DRAFT_DIM];
    uint head = at.x;
    uint r = at.y;
    device const float* row = qkv + r * DRAFT_QKV;
    if (head >= DRAFT_HEADS + DRAFT_SHARED) {
        uint kh = head - DRAFT_HEADS - DRAFT_SHARED;
        values[(r * DRAFT_SHARED + kh) * DRAFT_DIM + t] = row[2304 + kh * DRAFT_DIM + t];
        return;
    }
    bool query = head < DRAFT_HEADS;
    float x = row[head * DRAFT_DIM + t];
    float total = group_sum(x * x, room, lane, group, 4);
    float n = bf(x * rsqrt(total / float(DRAFT_DIM) + 1e-6f) * (query ? qn[t] : kn[t]));
    normed[t] = n;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float turned = draft_turn(n, normed, t, v[0] + r, inverse);
    if (query) {
        q[(r * DRAFT_HEADS + head) * DRAFT_DIM + t] = turned;
    } else {
        k[(r * DRAFT_SHARED + head - DRAFT_HEADS) * DRAFT_DIM + t] = turned;
    }
}

kernel void draft_ring(device const float* kv [[buffer(0)]], device const float* kn [[buffer(1)]],
                       device const float* inverse [[buffer(2)]], device float* keys [[buffer(3)]],
                       device float* values [[buffer(4)]], constant uint* v [[buffer(5)]],
                       uint2 at [[threadgroup_position_in_grid]], uint t [[thread_index_in_threadgroup]],
                       uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float room[4];
    threadgroup float normed[DRAFT_DIM];
    uint head = at.x;
    uint r = at.y;
    uint position = v[0] + r;
    uint slot = position % DRAFT_WINDOW;
    device const float* row = kv + r * 512;
    if (head >= DRAFT_SHARED) {
        uint kh = head - DRAFT_SHARED;
        values[(kh * DRAFT_WINDOW + slot) * DRAFT_DIM + t] = row[256 + kh * DRAFT_DIM + t];
        return;
    }
    float x = row[head * DRAFT_DIM + t];
    float total = group_sum(x * x, room, lane, group, 4);
    float n = bf(x * rsqrt(total / float(DRAFT_DIM) + 1e-6f) * kn[t]);
    normed[t] = n;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    keys[(head * DRAFT_WINDOW + slot) * DRAFT_DIM + t] = draft_turn(n, normed, t, position, inverse);
}

kernel void draft_attend(device const float4* q [[buffer(0)]], device const float4* k [[buffer(1)]],
                         device const float4* values [[buffer(2)]], device const float4* ring_keys [[buffer(3)]],
                         device const float4* ring_values [[buffer(4)]], device float4* out [[buffer(5)]],
                         constant uint* v [[buffer(6)]], uint2 at [[threadgroup_position_in_grid]],
                         uint lane [[thread_index_in_simdgroup]], uint group [[simdgroup_index_in_threadgroup]]) {
    threadgroup float highs[8];
    threadgroup float sums[8];
    threadgroup float4 parts[8][32];
    uint head = at.x;
    uint r = at.y;
    uint kh = head / 8;
    uint anchor = v[0];
    uint position = anchor + r;
    uint start = position >= DRAFT_WINDOW - 1 ? position - (DRAFT_WINDOW - 1) : 0;
    uint context = anchor > start ? anchor - start : 0;
    uint total = context + r + 1;
    float4 query = q[(r * DRAFT_HEADS + head) * 32 + lane];
    float high = -INFINITY;
    float sum = 0.0f;
    float4 acc = 0.0f;
    for (uint index = group; index < total; index += 8) {
        float4 key;
        float4 value;
        if (index < context) {
            uint slot = (start + index) % DRAFT_WINDOW;
            key = ring_keys[(kh * DRAFT_WINDOW + slot) * 32 + lane];
            value = ring_values[(kh * DRAFT_WINDOW + slot) * 32 + lane];
        } else {
            uint j = index - context;
            key = k[(j * DRAFT_SHARED + kh) * 32 + lane];
            value = values[(j * DRAFT_SHARED + kh) * 32 + lane];
        }
        float score = simd_sum(dot(query, key)) * 0.08838834765f;
        float next = max(high, score);
        float fade = fast::exp(high - next);
        float p = fast::exp(score - next);
        sum = sum * fade + p;
        acc = acc * fade + p * value;
        high = next;
    }
    if (lane == 0) {
        highs[group] = high;
        sums[group] = sum;
    }
    parts[group][lane] = acc;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (group != 0) {
        return;
    }
    float top = -INFINITY;
    for (uint g = 0; g < 8; g++) {
        top = max(top, highs[g]);
    }
    float whole = 0.0f;
    float4 merged = 0.0f;
    for (uint g = 0; g < 8; g++) {
        if (highs[g] == -INFINITY) {
            continue;
        }
        float fade = fast::exp(highs[g] - top);
        whole += fade * sums[g];
        merged += fade * parts[g][lane];
    }
    float4 result = merged / whole;
    out[(r * DRAFT_HEADS + head) * 32 + lane] = float4(bf(result.x), bf(result.y), bf(result.z), bf(result.w));
}

kernel void draft_swiglu(device const float* gate [[buffer(0)]], device const float* up [[buffer(1)]],
                         device float* out [[buffer(2)]], uint i [[thread_position_in_grid]]) {
    out[i] = bf(up[i] * silu(gate[i]));
}

inline uint tile_slot(uint e) {
    return 8 * ((e >> 2) & 3) + 4 * (e >> 4) + (e & 3);
}

kernel void draft_rescore(device const char* tiles [[buffer(0)]], device const float* last [[buffer(1)]],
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
