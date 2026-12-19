# BiliPaw (`bilipaw`)

纯 Windows 平台 · **纯 Rust + GPUI** 原生 B 站客户端，遵循官方 **HyperOS Miuix** (`compose-miuix-ui/miuix`) 与 **BiliPai** 纯净纯色表面与 **Folme 弹簧动效** 体系，直连高性能原生 Rust 引擎套件。

## 核心特性

- **极低占用与原生 60fps 渲染**：基于 Zed 开源的 DirectX GPUI 框架，Release 便携版体积约 19 MB，常驻内存约 120 MB。
- **纯正 Miuix 纯色界面与 Folme 弹簧动效**：
  - 采用官方 Miuix 中性纯色表面层级（深色 `#0D0D0D / #161616 / #242424`，浅色 `#F7F7F7 / #FFFFFF / #F0F0F0`）与 `16dp` 卡片圆角体系，可选 12 套精选主题主色与深浅双模式，配置自动持久化。
  - 完整实现 HyperOS Folme 弹簧积分器（开关回弹、侧栏平滑折叠、检视栏滑动分段标签、剧场模式折叠、弹窗与悬浮控件弹簧入场）。
  - **真正的视频沉浸全屏**：播放页与直播间支持双击 / `F` / `Enter` / `F11` / 按钮一键铺满整个显示器，自动隐藏标题栏、导航栏与右侧检查器，按 `Esc` 一键退出。
- **原生 Rust 核心引擎（`pili_core`）**：
  - 多 CDN 并发 Range 代理加速（512 KiB 快速分块 + 自动降权慢速 PCDN、优选官方 UPOS 镜像 + 3 秒自动故障切换）。
  - 多线程断点续传分块下载 + 纯 Rust 零重编码无损 MP4 封装器（`mp4_muxer`）。
  - 60fps 无重叠弹幕排轨 + Pakku 重复弹幕智能合并 + 高能弹幕密度波形曲线。
  - 直播间高并发 WebSocket + Brotli/Zlib 实时弹幕引擎（`live_danmaku`）。
- **专业音视频内核（`pili_mpv`）**：
  - D3D11VA 硬解 + **自动杜比视界（Profile 5/8）与 HDR10/HLG `libplacebo` BT.2390 色调映射**（彻底告别偏紫与过曝）。
  - 验证通过的两级音频链：`@pilinara_norm`（动态响度增强 / `dynaudnorm` / B 站 2-Pass `loudnorm`）→ `@pilinara_volume_boost`（`alimiter` 0% ~ 400% 防削波软限幅增益）。
- **完整 B 站协议闭环（`pili_bili`）**：
  - SPI `buvid3`/`buvid4`、WBI 签名、网页端二维码扫码登录与 Cookie 本地持久化（自动兼容迁移旧版 `PiliNara-GPUI` 配置）。
  - 首页推荐、综合热门、每周必看、关注动态（紧凑三向 UP 栏 + 大封面动态流）、番剧热播榜、直播广场、听视频播客、UP 主空间、消息中心、全站中文 IME 搜索与 BV/链接直达。
  - 真实点赞、投币、收藏、关注、实时发弹幕、评论楼中楼、AI 摘要、时间轴笔记与 15 秒观看进度同步。

## 本地构建（Windows）

需要安装 Rust (MSVC toolchain) 与 Windows 10/11 SDK（含 `fxc.exe`）：

```powershell
$fxc = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Filter fxc.exe -Recurse | Where-Object { $_.FullName -like '*\x64\*' } | Select-Object -First 1
$env:PATH = "$($fxc.DirectoryName);$env:PATH"
cargo test --workspace
cargo build --release --bin pili_app
```

将 `target\release\pili_app.exe`（可重命名为 `BiliPaw.exe`）与 `libmpv-2.dll` 置于同一目录即可运行。
