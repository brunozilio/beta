constant uint HARMONICS = 9;
constant uint FRAME = 300;
constant uint WINDOW = 20;
constant uint HOP = 5;
constant uint BINS = 11;

struct Source {
    uint frames;
    uint seed;
    float noise;
};

kernel void excite(device const float *pitch [[buffer(0)]], device const float *phase [[buffer(1)]],
                   device const float *w [[buffer(2)]], device float *y [[buffer(3)]],
                   constant Source &p [[buffer(4)]], uint n [[thread_position_in_grid]]) {
    if (n >= p.frames * FRAME) return;
    float place = max((float(n % FRAME) + 0.5f) / FRAME - 0.5f, -0.5f);
    int frame = int(n / FRAME);
    int low = place < 0 ? frame - 1 : frame;
    float part = place < 0 ? place + 1.0f : place;
    if (low < 0) {
        low = 0;
        part = 0;
    }
    int high = min(low + 1, int(p.frames) - 1);
    float voiced = pitch[frame] > 10.0f ? 1.0f : 0.0f;
    float loud = (voiced * 0.003f + (1.0f - voiced) * 0.1f / 3.0f) * p.noise;
    float sum = w[HARMONICS];
    for (uint h = 0; h < HARMONICS; h++) {
        device const float *from = phase + low * HARMONICS * 2 + h * 2;
        float step = high == low ? 0.0f : phase[high * HARMONICS * 2 + h * 2 + 1];
        float turn = fract(from[0] + step * part);
        float tone = 0.1f * sin(2.0f * M_PI_F * turn) * voiced;
        float hiss = p.noise > 0 ? loud * normal_noise(p.seed, n * HARMONICS + h) : 0.0f;
        sum += w[h] * (tone + hiss);
    }
    y[n] = bounded_tanh(sum);
}

struct Spectrum {
    uint samples;
    uint frames;
};

kernel void analyze(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                    constant Spectrum &p [[buffer(2)]], uint2 at [[thread_position_in_grid]]) {
    uint columns = wide(2 * BINS);
    if (at.y >= p.frames || at.x >= columns) return;
    if (at.x >= BINS) {
        if (at.x >= 2 * BINS) y[at.y * columns + at.x] = 0.0f;
        return;
    }
    float real = 0, imaginary = 0;
    for (uint n = 0; n < WINDOW; n++) {
        int from = int(at.y * HOP + n) - int(WINDOW / 2);
        if (from < 0) from = -from;
        if (from >= int(p.samples)) from = 2 * int(p.samples) - 2 - from;
        float window = 0.5f - 0.5f * cos(2.0f * M_PI_F * n / WINDOW);
        float angle = 2.0f * M_PI_F * ((at.x * n) % WINDOW) / WINDOW;
        real += x[from] * window * cos(angle);
        imaginary -= x[from] * window * sin(angle);
    }
    if (at.x == 0 || at.x == BINS - 1) imaginary = 0;
    y[at.y * columns + at.x] = sqrt(real * real + imaginary * imaginary);
    y[at.y * columns + BINS + at.x] = atan2(imaginary, real);
}

kernel void synthesize(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                       constant Spectrum &p [[buffer(2)]], uint at [[thread_position_in_grid]]) {
    if (at >= p.samples) return;
    uint columns = wide(2 * BINS);
    uint place = at + WINDOW / 2;
    float sum = 0, weight = 0;
    uint last = min(place / HOP, p.frames - 1);
    for (uint frame = last; place - frame * HOP < WINDOW; frame--) {
        uint n = place - frame * HOP;
        device const float *from = x + frame * columns;
        float value = 0;
        for (uint bin = 0; bin < BINS; bin++) {
            float twice = bin == 0 || bin == BINS - 1 ? 1.0f : 2.0f;
            float angle = 2.0f * M_PI_F * ((bin * n) % WINDOW) / WINDOW;
            value += twice * exp(from[bin]) * cos(angle + sin(from[BINS + bin]));
        }
        float window = 0.5f - 0.5f * cos(2.0f * M_PI_F * n / WINDOW);
        sum += value / WINDOW * window;
        weight += window * window;
        if (frame == 0) break;
    }
    y[at] = weight > 1e-10f ? sum / weight : sum;
}
