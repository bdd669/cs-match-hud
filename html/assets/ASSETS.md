# 官网素材

```text
html/assets/
├── brand/
│   └── logo.png
└── screenshots/
    ├── counter-strafing.png
    └── gameplay.webp
```

- `brand/logo.png`：沿用项目品牌标识。
- `screenshots/counter-strafing.png`：原有实机截图，保持原路径供仓库 README 引用；未放大到官网大屏。
- `screenshots/gameplay.webp`：从仓库 `videos/src/counter-strafing/assets/gameplay-demo.mp4` 截取的实机画面，1600 × 900，约 133 KiB，用于首屏和社交分享预览。没有 AI 生成或伪造游戏界面。
- 实机视频：嵌入用户指定的 [B 站视频 BV1YbuA6pEJZ](https://www.bilibili.com/video/BV1YbuA6pEJZ)，使用 `player.bilibili.com` 官方 iframe 播放器，关闭自动播放并提供原视频链接。官网不再存放视频副本；仓库 `videos/` 中的制作源素材独立保留。

页面中的折线、轨迹、同步率图示由 HTML/SVG 绘制，明确标注“演示数据”，并提供文字替代说明。替换 B 站视频时，需同步更新 iframe 的 BV 号、原视频链接及本说明，并检查嵌入播放。
