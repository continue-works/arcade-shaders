# Continue 自有 xBR 基础 pass 验证

日期：2026-11-28。

`upstream/continue/support/` 的三个 MIT 辅助 pass 是 Continue contributors 独立实现，分别执行常见幂律 gamma 变换及 Rec.709 亮度点乘。`InputGamma` / `OutputGamma` 参数 ID、默认值 1、范围 1–3、步长 0.05 保持不变；gamma pass 的 alpha 固定为 1；亮度 pass 保留 RGB，将亮度写入 alpha。自有 `upstream/continue/nearest.slangp` 也统一采用 MIT 许可并明确标记 Continue 来源。

使用真实 Continue Dash Metal `ShaderPreviewRenderer`，在 1280×960 输出上对照固定上游辅助 pass：输入自有像素图与 173×127 RGBA 测试图，分别测试两种 gamma 的 1、1.8、2.2、3 四个值及亮度 pass，共 18 组。全部输出逐像素 RGBA 比较为 0 个差异像素、最大通道差 0，PNG 摘要也全部一致。见 `2026-11-28-continue-support-metal.json`。

随后在完整 `xbr-lv2` 和 `super-xbr` 两条预设链中，仅替换这三个辅助文件，分别渲染两种输入，共 4 组。全部同样为 0 个差异像素、最大通道差 0，PNG 摘要一致。见 `2026-11-28-continue-xbr-pipeline-metal.json`。

逐文件替换表、原始与新文件 SHA-256、来源和许可在 `2026-11-28-continue-support-replacements.json`。原始输入、预设树及输出保存在 `/Volumes/GM9000/Continue/work/2026-11-28/shader-batch/stock-replacement/`。发布时仅用自有文件替换对应辅助 pass，xBR 主算法保持原字节和各自上游许可。以上为本机 Metal 静态验证，不提升为所有 GPU 后端或时序验收。
