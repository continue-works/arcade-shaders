# Continue 自有直通 pass 的 Metal 对照验证

日期：2026-11-28。源码：`upstream/continue/stock.slang`；许可：`LICENSES/continue-shader-MIT.txt`。

Continue 自有实现仅使用 Slang / librashader 的通用宿主接口，自行完成顶点 MVP 变换、传递纹理坐标和输入纹理采样。未复制或重新许可上游 `stock.slang`。采样方式由 preset 的 `filter_linear0` 控制。

使用 Continue Dash 的真实 Metal `ShaderPreviewRenderer` 对照固定上游 `2b0530bac0e8083d9d643c194929dc0a6b69bd35` 的 `stock.slang`。两套实现分别处理自有像素测试画面、173×127 的 RGBA 渐变/棋盘测试图，各测试最近邻与线性采样，统一输出 1280×960。

四组逐像素 RGBA 比较均为 **0 个差异像素、最大通道差 0**，输出 PNG SHA-256 同样一致。机器记录见 `2026-11-28-continue-stock-metal.json`。原始输入、预设及两套输出保存在 `/Volumes/GM9000/Continue/work/2026-11-28/shader-batch/stock-replacement/`。

该证据覆盖本机 Metal 的直通行为与两种采样，不代表所有 GPU 后端或包含此 pass 的整个 Shader 家族已逐平台验收。发布配方替换辅助 pass 时，应记录原始与新文件 SHA-256、自有来源和 MIT 许可，并保留其余上游文件的原始来源信息。
