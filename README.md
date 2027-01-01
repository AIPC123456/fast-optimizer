# 极速优化大师 2027 V1.1（Rust 原生轻量开源版）

面向 Windows 11 的系统优化工具，使用 Rust + eframe/egui 原生 GUI 编写，单 exe、无 WebView2 运行时依赖。
本版本**无授权、无密钥、无联网验证，全部功能免费开放**，按开源项目发布。

- 署名：风影
- 当前版本：2027 V1.1
- 运行平台：Windows 11（x64）

## 功能一览（8 个主导航）

### 🚀 内存加速
- 物理内存 / 提交内存快照、占用进度条。
- 后台进程清单（名称 / 占用 / 分级建议 / 说明），可结束选中进程。
- 一键加速、深度释放工作集（EmptyWorkingSet）、清理系统备用 / 修改页面列表。

### ⚙ 系统优化
- 数据驱动的注册表 / 策略开关，每项可单独还原，写入 HKCU/HKLM 与 `sc config` 后**重启依然生效**。
- 覆盖视觉效果、后台服务、隐私安全、电源计划、休眠 / 快速启动、TCP / DNS 调优等类别。

### 🖥 桌面优化
- 任务栏、开始菜单、资源管理器、外观、桌面图标、隐私等 28 项可逆开关。
- 一键推荐、恢复默认、重启资源管理器。

### 🧩 软件优化
- **已落地**：缩略图 / 图标缓存修复、Edge 广告 / 推荐 / 侧边栏 / 后台常驻优化（含恢复默认）、开机启动项枚举与禁用、安卓应用入口（调用 ApkStart 引擎）。
- **预留入口**：设计软件断网、网速优化、CAD 缺字体修复、燕秀 → 天正 T30、开机服务、图片转 ICO（界面与标签保留，动作随后续版本完善）。

### 🧹 系统维护
- **垃圾清理**：系统临时文件、Windows 更新缓存、浏览器（Edge/Chrome/Firefox/Brave/Vivaldi/Opera）缓存、着色器与显卡缓存、错误报告与转储、日志、传递优化缓存、开发包管理器缓存、回收站、最近使用痕迹等，扫描后逐项勾选清理。
- **已落地**：大文件查找（阈值可调，按大小排序）、Windows 搜索索引（查询 / 启用 / 停用 / 重建）、卸载残留入口（调用 Geek 卸载引擎）。
- **预留入口**：重复文件、插件清理、预装应用、注册表残留。

### 🔧 系统修复
- **已落地**：硬件信息（CPU / 内存 / 系统）、驱动更新检查（Windows Update COM）、磁盘分区入口（调用 DiskGenius 引擎）、SFC / DISM / chkdsk / 重置应用商店、网络栈重置（刷新 DNS、Winsock / TCPIP / 防火墙）。
- **预留入口**：显卡 / 磁盘 / 电池 WMI 详情、深度数据恢复。

### 🛒 软件商店
- 常用软件目录（90+ 款，18 分类），支持搜索、分类筛选、winget / 官网一键安装。
- Komi / GitHub 开源应用目录（离线兜底 + 联网更新），可搜索、跳转主页、打开发行页下载。

### ℹ 使用说明
- 版本信息、功能来源致谢、合规声明。
- 内置收款二维码（`donate` feature），下方标注“谢谢捐赠”；开源仓库默认关闭该 feature。

## 技术栈

| 用途 | 依赖 |
| --- | --- |
| 原生 GUI | eframe / egui 0.38 |
| 系统信息 | sysinfo 0.40 |
| 注册表 | winreg 0.56 |
| HTTP | ureq 3.6 |
| 图片解码 | image 0.25 |
| 序列化 | serde / serde_json |
| 目录 | dirs 7 |

## 构建

环境：Rust 1.101（MSVC 工具链，Windows SDK）。

```powershell
# 普通构建（不含收款二维码）
cargo build --release

# 内嵌收款二维码：把图片放到 assets/donate.jpg 后，开启 donate feature
cargo build --release --features donate
```

产物：`target/release/fast-optimizer.exe`（单 exe，约 14–15 MB，已 strip、LTO、panic=abort）。

## 目录结构

```
RustOptimizer/
├── src/
│   ├── main.rs      # 界面导航、8 页面与子标签
│   ├── ui.rs        # 配色、卡片、按钮、子标签条
│   ├── reg.rs       # 注册表读写 / 外部命令 / 进程拉起
│   ├── cleaner.rs   # 清理项清单、扫描、清理
│   ├── memory.rs     # 内存快照、进程、工作集、缓存清理
│   ├── optimizer.rs  # 可还原的系统优化项清单
│   ├── desktop.rs    # 桌面 / 资源管理器 28 项开关
│   ├── startup.rs    # 开机启动项枚举 / 禁用
│   ├── appstore.rs   # 常用软件目录与安装
│   ├── store.rs      # Komi 目录解析与资产拉取
│   ├── engines.rs    # 外部引擎定位 / 拉起 / 快捷方式
│   └── tools.rs      # Edge / 缩略图 / 索引 / 网络 / 修复 / 大文件
├── assets/          # 离线目录兜底（komi-windows.json）；donate.jpg 不入库
└── Cargo.toml
```

## 致谢

- Komi Store —— GitHub 开源应用目录
- krezio/roomy —— 垃圾清理目录思路（MIT）
- memreduct —— 工作集释放 / 备用列表清理思路
- egui / eframe、sysinfo、ureq、serde、winreg 等 Rust 生态项目

## 第三方引擎说明

磁盘分区、强制卸载、桌面美化、安卓安装等第三方引擎**未内嵌进单 exe**；需要时由本机已装程序或外部安装包提供，本工具不随包分发其安装包。

> 部分系统级操作（HKLM 策略、服务启停、网络栈重置、DISM / chkdsk）需要以管理员身份运行；普通身份下相关写入会被系统静默跳过。

## 许可

MIT License，见 `LICENSE`。
