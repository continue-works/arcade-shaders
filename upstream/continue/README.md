# Continue 自有 Shader 辅助实现

`stock.slang` 是 Continue contributors 独立编写的最小直通 pass，采用 MIT 许可。实现只执行顶点 MVP 变换、传递纹理坐标并采样输入图像；最近邻或线性采样以及输出尺寸由 preset 声明。

本文件不复制或重新许可 `libretro/slang-shaders/stock.slang`。`MVP`、`Source`、stage pragma 和 location/binding 是 Slang / librashader 的宿主接口声明。

打包引用本文件时，保留文件内版权和 SPDX 头，并随包携带 `LICENSES/continue-shader-MIT.txt`。如为了保持既有 preset 的相对路径将其复制为包内 `stock.slang`，来源记录必须指向本文件的实际 SHA-256，不能继续声称该载荷是上游 commit 的原始文件。

`nearest.slangp` 是 Continue 自有最近邻直通配置。`support/linearize.slang` 与 `support/delinearize.slang` 分别执行输入 gamma 幂律和输出 gamma 逆幂律，保留 `InputGamma` / `OutputGamma` 参数 ID、默认值及范围，输出 alpha 为 1。`support/luma.slang` 保留 RGB，在 alpha 存入 Rec.709 加权亮度。以上均为 Continue contributors 独立实现，统一采用 `LICENSES/continue-shader-MIT.txt` 中的 MIT 许可，不改变 xBR 主算法的来源或许可。
