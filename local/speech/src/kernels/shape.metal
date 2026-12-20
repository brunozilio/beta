struct Gather {
    uint rows;
    uint from_columns;
    uint offset;
    uint columns;
};

kernel void gather(device const float *x [[buffer(0)]], device const uint *index [[buffer(1)]],
                   device float *y [[buffer(2)]], constant Gather &p [[buffer(3)]],
                   uint2 at [[thread_position_in_grid]]) {
    uint to = wide(p.columns);
    uint column = p.offset + at.x;
    if (at.y >= p.rows || column >= to) return;
    if (at.x < p.from_columns)
        y[at.y * to + column] = x[index[at.y] * wide(p.from_columns) + at.x];
    else if (column >= p.columns)
        y[at.y * to + column] = 0.0f;
}

struct Pad {
    uint rows;
    uint columns;
    uint front;
    uint total;
};

kernel void pad(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                constant Pad &p [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    if (at.y >= p.total || at.x >= columns) return;
    bool inside = at.y >= p.front && at.y < p.front + p.rows;
    y[at.y * columns + at.x] = inside ? x[(at.y - p.front) * columns + at.x] : 0.0f;
}

struct Mix {
    uint rows;
    uint columns;
    float first;
    float second;
};

kernel void mix_rows(device const float *a [[buffer(0)]], device const float *b [[buffer(1)]],
                     device float *y [[buffer(2)]], constant Mix &p [[buffer(3)]],
                     uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    if (at.y >= p.rows || at.x >= columns) return;
    uint i = at.y * columns + at.x;
    y[i] = p.first * a[i] + p.second * b[i];
}

struct Bend {
    uint rows;
    uint columns;
    uint kind;
    float slope;
};

kernel void bend(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                 constant Bend &p [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(p.columns);
    if (at.y >= p.rows || at.x >= columns) return;
    uint i = at.y * columns + at.x;
    float v = x[i];
    if (p.kind == 0) {
        y[i] = v > 0 ? v : v * p.slope;
    } else if (p.kind == 2) {
        y[i] = v / (1.0f + exp(-v));
    } else {
        float curve = bounded_tanh(0.7978845608f * (v + 0.044715f * v * v * v));
        y[i] = 0.5f * v * (1.0f + curve);
    }
}
