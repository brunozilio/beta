inline device const uchar* native_group(uint format, device const uchar* row, uint group, thread uchar* code, thread uchar* high) {
    uint j = group % 8;
    if (format == Q4K || format == Q5K) {
        device const uchar* b = row + (group / 8) * (format == Q5K ? 176 : 144);
        device const uchar* qs = b + (format == Q5K ? 48 : 16) + 32 * (j / 2);
        for (uint l = 0; l < 32; l++) {
            code[l] = (qs[l] >> (4 * (j % 2))) & 15;
            high[l] = format == Q5K ? (b[16 + l] >> j) & 1 : 0;
        }
        return b;
    }
    if (format == Q6K) {
        device const uchar* b = row + (group / 8) * 210;
        uint n = j / 4;
        uint part = j % 4;
        for (uint l = 0; l < 32; l++) {
            code[l] = (b[64 * n + (part & 1) * 32 + l] >> (part >= 2 ? 4 : 0)) & 15;
            high[l] = (b[128 + 32 * n + l] >> (2 * part)) & 3;
        }
        return b;
    }
    if (format == IQ4XS) {
        device const uchar* b = row + (group / 8) * 136;
        device const uchar* qs = b + 8 + 16 * j;
        for (uint l = 0; l < 16; l++) {
            code[l] = qs[l] & 15;
            code[l + 16] = qs[l] >> 4;
        }
        return b;
    }
    device const uchar* b = row + group * 34;
    for (uint l = 0; l < 32; l++) {
        code[l] = b[2 + l];
    }
    return b;
}

kernel void repack(device const uchar* native [[buffer(0)]], device uchar* out [[buffer(1)]],
                   constant uint* v [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint format = v[0];
    uint rows = v[1];
    uint columns = v[2];
    uint count = v[3];
    uint row_bytes = v[4];
    uint group = at.x;
    if (at.y >= count || group >= columns / 32) {
        return;
    }
    Layout l = layout_of(format);
    uint expert = at.y / rows;
    uint row = at.y % rows;
    device uchar* base = out + ulong(expert) * plane_bytes(l, rows, columns);
    ulong3 spots = plane_spots(l, rows, columns, row, group);
    uchar code[32];
    uchar high[32];
    device const uchar* b = native_group(format, native + ulong(at.y) * row_bytes, group, code, high);
    for (uint c = 0; c < 4; c++) {
        uint word = 0;
        uint bits = 0;
        for (uint p = 0; p < 4; p++) {
            uint e0 = 16 * (p >> 1) + 4 * c + 2 * (p & 1);
            if (format == IQ4XS) {
                word |= (uint(code[e0]) | (uint(code[e0 + 1]) << 4)) << (8 * p);
            } else if (format == Q8) {
                base[spots.x + 8 * c + 2 * p] = code[e0];
                base[spots.x + 8 * c + 2 * p + 1] = code[e0 + 1];
            } else {
                word |= (uint(code[e0]) << (4 * p)) | (uint(code[e0 + 1]) << (16 + 4 * p));
            }
            if (format == Q5K) {
                bits |= (uint(high[e0]) << (2 * p)) | (uint(high[e0 + 1]) << (2 * p + 1));
            } else if (format == Q6K) {
                bits |= (uint(high[e0]) << (4 * p)) | (uint(high[e0 + 1]) << (4 * p + 2));
            }
        }
        if (format != Q8) {
            *(device uint*)(base + spots.x + 4 * c) = word;
        }
        if (format == Q5K) {
            base[spots.y + c] = uchar(bits);
        } else if (format == Q6K) {
            *(device ushort*)(base + spots.y + 2 * c) = ushort(bits);
        }
    }
    if (group % l.groups != 0) {
        return;
    }
    device uchar* meta = base + spots.z;
    if (format == Q6K) {
        for (uint i = 0; i < 18; i++) {
            meta[i] = b[192 + i];
        }
        meta[18] = 0;
        meta[19] = 0;
        return;
    }
    for (uint i = 0; i < l.meta; i++) {
        meta[i] = b[i];
    }
}
