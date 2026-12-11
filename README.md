# PiliNara-GPUI

纯 Windows 平台 · **纯 Rust + GPUI** 原生 B 站客户端，融合 **HyperOS Miuix** 与 **BiliPai** 液态主题选色与 **Folme 弹簧动效** 体系，直连高性能原生 Rust 引擎套件。

## 核心特性

- **极低占用与原生 60fps 渲染**：基于 Zed 开源的 DirectX GPUI 框架，Release 便携版体积约 19 MB，常驻内存约 125 MB。
- **Miuix / BiliPai 动效与 12 色液态主题**：
  - 完整实现 HyperOS Folme 弹簧积分器（开关回弹过冲、左轨悬浮滑块、检视栏滑动分段标签、剧场模式顺滑折叠、页面与弹窗弹簧入场）。
  - 12 套精选主题色板（经典蓝、樱花粉、晴空蓝、薄荷绿、梦幻紫、活力橙、珊瑚红、翡翠青、靛空蓝、琥珀金、星云紫、雾霭蓝灰）+ 液态微染色 + 深浅双模式，配置自动持久化。
- **原生 Rust 核心引擎（`pili_core`）**：
  - 多 CDN 并发 Range 代理加速（512 KiB 快速分块 + 自动降权慢速 PCDN、优选官方 UPOS 镜像 + 3 秒自动故障切换）。
  - 多线程断点续传分块下载 + 纯 Rust 零重编码无损 MP4 封装器（`mp4_muxer`）。
  - 60fps 无重叠弹幕排轨 + Pakku 重复弹幕智能合并 + 高能弹幕密度波形曲线。
  - 直播间高并发 WebSocket + Brotli/Zlib 实时弹幕引擎（`live_danmaku`）。
- **专业音视频内核（`pili_mpv`）**：
  - D3D11VA 硬解 + **自动杜比视界（Profile 5/8）与 HDR10/HLG `libplacebo` BT.2390 色调映射**（彻底告别偏紫与过曝）。
  - 验证通过的两级音频链：`@pilinara_norm`（动态响度增强 / `dynaudnorm` / B 站 2-Pass `loudnorm`）→ `@pilinara_volume_boost`（`alimiter` 0% ~ 400% 防削波软限幅增益）。
- **完整 B 站协议闭环（`pili_bili`）**：
  - SPI `buvid3`/`buvid4`、WBI 签名、网页端二维码扫码登录与 Cookie 本地持久化。
  - 首页推荐、综合热门、关注动态、番剧热播榜、直播广场、全站中文 IME 搜索与 BV/链接直达。
  - 真实点赞、投币、收藏、关注、实时发弹幕与 15 秒观看进度同步。

## 本地构建（Windows）

需要安装 Rust (MSVC toolchain) 与 Windows 10/11 SDK（含 `fxc.exe`）：

```powershell
$fxc = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Filter fxc.exe -Recurse | Where-Object { $_.FullName -like '*\x64\*' } | Select-Object -First 1
$env:PATH = "$($fxc.DirectoryName);$env:PATH"
cargo test --workspace
cargo build --release --bin pili_app
```

将 `target\release\pili_app.exe` 与 `libmpv-2.dll` 置于同一目录即可运行。
