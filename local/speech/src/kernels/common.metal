#include <metal_stdlib>
#include <metal_simdgroup_matrix>
using namespace metal;

constant uint LANES = 32;

inline uint wide(uint columns) {
    return (columns + 7) & ~7u;
}

inline float bounded_tanh(float value) {
    return tanh(clamp(value, -20.0f, 20.0f));
}

inline float uniform_noise(thread uint &state) {
    state = state * 747796405u + 2891336453u;
    uint word = ((state >> ((state >> 28) + 4)) ^ state) * 277803737u;
    return float((word >> 22) ^ word) * 2.3283064e-10f;
}

inline float normal_noise(uint seed, uint index) {
    uint state = seed ^ (index * 2654435769u);
    float radius = sqrt(-2.0f * log(max(uniform_noise(state), 1e-7f)));
    return radius * cos(2.0f * M_PI_F * uniform_noise(state));
}
