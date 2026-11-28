#version 450
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Continue contributors
// Continue 自有幂律色彩变换；输出 alpha 为 1。
#pragma parameter OutputGamma "OUTPUT GAMMA" 1.0 1.0 3.0 0.05
layout(push_constant) uniform ContinueGamma {
    float OutputGamma;
} gamma;

#pragma stage vertex
layout(location = 0) in vec4 vertex_position;
layout(location = 1) in vec2 vertex_uv;
layout(location = 0) out vec2 sample_uv;
layout(set = 0, binding = 0, std140) uniform ContinueTransform {
    mat4 MVP;
} transform;

void main() {
    sample_uv = vertex_uv;
    gl_Position = transform.MVP * vertex_position;
}

#pragma stage fragment
layout(location = 0) in vec2 sample_uv;
layout(location = 0) out vec4 transformed_color;
layout(set = 0, binding = 1) uniform sampler2D Source;

void main() {
    vec3 input_rgb = texture(Source, sample_uv).rgb;
    vec3 exponent = vec3(1.0 / gamma.OutputGamma);
    transformed_color = vec4(pow(input_rgb, exponent), 1.0);
}
