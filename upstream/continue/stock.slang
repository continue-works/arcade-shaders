#version 450
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Continue contributors
// Continue 自有直通 pass。采样方式与缩放比例由引用它的 preset 决定。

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
layout(location = 0) out vec4 sampled_color;
layout(set = 0, binding = 1) uniform sampler2D Source;

void main() {
    sampled_color = texture(Source, sample_uv);
}
