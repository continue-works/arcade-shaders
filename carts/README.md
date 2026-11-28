# 正式 Shader 卡带源码

每个子目录是一张自包含、可复现的正式发行源树，版本与下载摘要见 `../releases/curated-20261128.json`。

使用正式 Continue Cart CLI 重建：

```sh
continue-cart inspect carts/crt-royale
continue-cart pack carts/crt-royale --out crt-royale-0.1.0.cart
continue-cart verify crt-royale-0.1.0.cart
```

包内包含原始算法源码、Continue 自有基础实现、完整适用许可、双语参数、实际 Metal 对比媒体和来源记录。仅SMAA入口随抗锯齿卡带发行；FXAA继续保留为未发行候选。HDR和子帧支持不在本次正式发行内。
