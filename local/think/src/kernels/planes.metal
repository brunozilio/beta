#pragma clang fp reassociate(off)
#include <MetalPerformancePrimitives/MetalPerformancePrimitives.h>
using namespace mpp::tensor_ops;

constant uint TILE = 64;

constant half FOUR_HALF[16] = {-127, -104, -83, -65, -49, -35, -22, -10, 1, 13, 25, 38, 53, 69, 89, 113};

struct Layout {
    uint p0;
    uint p1;
    uint meta;
    uint groups;
};

inline Layout layout_of(uint format) {
    switch (format) {
    case Q4K:
        return {16, 0, 16, 8};
    case Q5K:
        return {16, 4, 16, 8};
    case Q6K:
        return {16, 8, 20, 8};
    case IQ4XS:
        return {16, 0, 8, 8};
    case AF4:
        return {16, 0, 4, 2};
    default:
        return {32, 0, 2, 1};
    }
}

struct Plane {
    device const uchar* p0;
    device const uchar* p1;
    device const uchar* meta;
};

inline ulong3 plane_spots(Layout l, uint rows, uint columns, uint row, uint group) {
    uint groups = columns / 32;
    ulong tile = row / TILE;
    ulong inside = row % TILE;
    ulong spot = (tile * groups + group) * TILE + inside;
    ulong first = ulong(rows) * groups * l.p0;
    ulong second = first + ulong(rows) * groups * l.p1;
    ulong unit = (tile * (groups / l.groups) + group / l.groups) * TILE + inside;
    return ulong3(spot * l.p0, first + spot * l.p1, second + unit * l.meta);
}

inline Plane plane_at(device const uchar* base, Layout l, uint rows, uint columns, uint row, uint group) {
    ulong3 spots = plane_spots(l, rows, columns, row, group);
    return {base + spots.x, base + spots.y, base + spots.z};
}

inline ulong plane_bytes(Layout l, uint rows, uint columns) {
    uint groups = columns / 32;
    return ulong(rows) * groups * (l.p0 + l.p1) + ulong(rows) * (groups / l.groups) * l.meta;
}

inline uint4 nibble_pairs(uint word) {
    return (uint4(word) >> uint4(0, 4, 8, 12)) & 0x000F000Fu;
}

inline uint spread_one(uint bits) {
    return (bits & 0x5555u) | ((bits & 0xAAAAu) << 15);
}

inline uint spread_two(uint bits) {
    return (bits & 0x3333u) | ((bits & 0xCCCCu) << 14);
}

inline float4 coef_k(uint4 h, uint j) {
    uint sc;
    uint m;
    if (j < 4) {
        uint sh = 8u * j;
        sc = (h.y >> sh) & 63u;
        m = (h.z >> sh) & 63u;
    } else {
        uint sh = 8u * (j - 4);
        uint w = h.w >> sh;
        sc = (w & 0xFu) | (((h.y >> sh) >> 6) & 3u) << 4;
        m = ((w >> 4) & 0xFu) | (((h.z >> sh) >> 6) & 3u) << 4;
    }
    float d = float(as_type<half>(ushort(h.x & 0xFFFF)));
    float dmin = float(as_type<half>(ushort(h.x >> 16)));
    return float4(d * float(sc), d * float(sc), -dmin * float(m), -dmin * float(m));
}

template <uint F>
constexpr Layout layout_const() {
    return F == Q4K ? Layout{16, 0, 16, 8}
         : F == Q5K ? Layout{16, 4, 16, 8}
         : F == Q6K ? Layout{16, 8, 20, 8}
         : F == IQ4XS ? Layout{16, 0, 8, 8}
         : F == AF4 ? Layout{16, 0, 4, 2}
         : Layout{32, 0, 2, 1};
}

template <uint F>
inline uint4 meta_load(device const uchar* m) {
    if (F == Q4K || F == Q5K) {
        return *(device const uint4*)m;
    }
    if (F == Q6K) {
        device const uint* w = (device const uint*)m;
        return uint4(w[0], w[1], w[2], w[3]);
    }
    if (F == IQ4XS) {
        return uint4(*(device const uint2*)m, 0, 0);
    }
    if (F == AF4) {
        return uint4(*(device const uint*)m, 0, 0, 0);
    }
    return uint4(*(device const ushort*)m, 0, 0, 0);
}

template <uint F>
inline float4 coef(uint4 mt, device const uchar* m, uint j) {
    if (F == Q4K || F == Q5K) {
        return coef_k(mt, j);
    }
    if (F == Q6K) {
        uint word = mt[j / 2] >> (16u * (j & 1));
        float d = float(*(device const half*)(m + 16));
        return float4(d * float(as_type<char>(uchar(word & 0xFFu))), d * float(as_type<char>(uchar((word >> 8) & 0xFFu))), 0, 0);
    }
    if (F == IQ4XS) {
        float d = float(as_type<half>(ushort(mt.x & 0xFFFF)));
        uint sh = mt.x >> 16;
        int ls = int((mt.y >> (4 * j)) & 0xF) | int(((sh >> (2 * j)) & 3) << 4);
        float s = d * float(ls - 32);
        return float4(s, s, 0, 0);
    }
    if (F == AF4) {
        float scale = as_type<float>(mt.x << 16);
        float offset = as_type<float>(mt.x & 0xFFFF0000u);
        return float4(scale, scale, offset, offset);
    }
    float d = float(as_type<half>(ushort(mt.x)));
    return float4(d, d, 0, 0);
}

inline half2 linear_pair(uint pair, uint zero, float s, float m) {
    float2 code = float2(as_type<half2>(pair | 0x64006400u) - half2(half(1024 + zero)));
    if (zero != 0) {
        return half2(code * s);
    }
    return half2(fma(code, float2(s), float2(m)));
}

template <uint F>
inline uint2 chunk_load(device const uchar* p0, device const uchar* p1, ushort c) {
    if (F == Q8) {
        return *(device const uint2*)(p0 + 8 * c);
    }
    uint word = *(device const uint*)(p0 + 4 * c);
    if (F == Q5K) {
        return uint2(word, spread_one(p1[c]));
    }
    if (F == Q6K) {
        return uint2(word, spread_two(*(device const ushort*)(p1 + 2 * c)));
    }
    return uint2(word, 0);
}

template <uint F>
inline void group_load(device const uchar* p0, device const uchar* p1, thread uint4& a, thread uint4& b) {
    a = *(device const uint4*)p0;
    if (F == Q8) {
        b = *(device const uint4*)(p0 + 16);
    } else if (F == Q5K) {
        b = uint4(*(device const uint*)p1, 0, 0, 0);
    } else if (F == Q6K) {
        b = uint4(*(device const uint2*)p1, 0, 0);
    } else {
        b = uint4(0);
    }
}

template <uint F>
inline uint2 group_chunk(uint4 a, uint4 b, ushort c) {
    if (F == Q8) {
        uint4 h = c < 2 ? a : b;
        return (c & 1) ? h.zw : h.xy;
    }
    if (F == Q5K) {
        return uint2(a[c], spread_one(b.x >> (16 * (c >> 1))) >> (8 * (c & 1)));
    }
    if (F == Q6K) {
        return uint2(a[c], spread_two(b[c >> 1] >> (16 * (c & 1))));
    }
    return uint2(a[c], 0);
}

template <uint F>
inline void chunk_open(uint2 q, float4 k, threadgroup const half2* table, thread half4& lo, thread half4& hi) {
    if (F == IQ4XS) {
        uchar4 b = as_type<uchar4>(q.x);
        lo = half4(half2(float2(table[b.x]) * k.x), half2(float2(table[b.y]) * k.x));
        hi = half4(half2(float2(table[b.z]) * k.y), half2(float2(table[b.w]) * k.y));
        return;
    }
    if (F == Q8) {
        half d = half(k.x);
        lo = half4(as_type<char4>(q.x)) * d;
        hi = half4(as_type<char4>(q.y)) * d;
        return;
    }
    uint4 pairs = nibble_pairs(q.x);
    uint zero = 0;
    if (F == Q5K) {
        pairs |= ((uint4(q.y) >> uint4(0, 2, 4, 6)) & 0x00010001u) << 4;
    } else if (F == Q6K) {
        pairs |= ((uint4(q.y) >> uint4(0, 4, 8, 12)) & 0x00030003u) << 4;
        zero = 32;
    }
    lo = half4(linear_pair(pairs.x, zero, k.x, k.z), linear_pair(pairs.y, zero, k.x, k.z));
    hi = half4(linear_pair(pairs.z, zero, k.y, k.w), linear_pair(pairs.w, zero, k.y, k.w));
}

inline void pair_table(threadgroup half2* table, uint tid, uint threads) {
    for (uint i = tid; i < 256; i += threads) {
        table[i] = half2(FOUR_HALF[i & 15], FOUR_HALF[i >> 4]);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
}
