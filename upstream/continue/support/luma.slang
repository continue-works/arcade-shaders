#version 450
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Continue contributors
// Continue 自有亮度辅助 pass：RGB 原样保留，alpha 存放 Rec.709 加权亮度。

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
    float luminance = dot(input_rgb, vec3(0.2126, 0.7152, 0.0722));
    transformed_color = vec4(input_rgb, luminance);
}
