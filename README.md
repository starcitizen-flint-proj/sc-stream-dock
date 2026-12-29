# sc-stream-dock（PilotDeck）

> 基于官方开源的 StarDeck v1.0.2（`cig-oss/sc-stardeck-plugin`，Rust）移植的 **Mirabox StreamDock** 版本，插件名为 **PilotDeck**。目标设备：StreamDock M18（M18V3 E，15 个 5×3 键、64×64 LCD、无旋钮/触摸屏）。复用官方 Star Citizen 遥测/动作接口，协议与数据层不变，主要改造 StreamDock 的清单、设备类型、Profile 生成、`setImage` 兼容与打包。

> **This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.**

## 当前状态

- ✅ 移植代码已完成（见 [docs/PORTING.md](docs/PORTING.md)）：StreamDock 清单/打包格式、`.streamDockProfile` 生成、M18 设备类型映射、`switchToProfile` 页码语义、`setImage` 路径/清空兼容、非官方品牌替换。
- ✅ **旋钮与触摸条功能已补移植**：7 个拨盘动作以 `Controllers: ["Knob"]` 声明，通过 `setImage` 绘制旋钮屏（按事件 `width`/`height` 自适应并居中），支持 `dialRotate`/`dialDown`/`dialUp`、`touchTap`（含 `tapPos` 映射到 200×100 设计坐标）和 `touchEvent`；不依赖 StreamDock 不支持的 `setFeedback`/`setFeedbackLayout`。
- ✅ 本机 WSL2 侧 `cargo check --workspace --all-targets` 通过；`cargo test --workspace --no-fail-fast` **1364 passed / 0 failed / 3 ignored**；完整生成链与 `.streamDockProfile` 产物已核对（详见 [docs/PORTING.md](docs/PORTING.md#53-最近一次测试记录2026-12-19wsl2-linux)）。Windows 交叉构建依赖 `cargo-xwin` + LLVM（本机环境未安装）。
- ✅ **中英文本地化已完成（第二阶段）**：清单本地化、PI 界面与中文字体（思源黑体 Bold 子集）接入按键/旋钮屏的 Rust 渲染文案；`Global Plugin Settings → Language` 可切换 `跟随 StreamDock / English / 简体中文`。详见 [docs/I18N.md](docs/I18N.md)。
- ⏳ **待实机验证**：在 Windows 宿主机的 StreamDock 应用上验证 M18（键面/切页），以及 N4 Pro/N4/M3 等带旋钮设备上的旋钮动作与触摸条（目前只内置 M18 Profile，旋钮动作需手动拖到旋钮位）；清单见 [docs/PORTING.md](docs/PORTING.md#实机验证清单windows--m18)。

## 主要功能（继承自 StarDeck）

按键显示游戏实时遥测，按下时触发游戏动作：

| 动作 | 显示/作用 |
| --- | --- |
| Trigger Action | 触发一个游戏动作（起落架、灯光等） |
| State Toggle | 显示开关状态并切换（起落架、电源、IFCS、门等） |
| Gauge | 以数字/进度条/环/曲线/刻度带显示任意遥测字段 |
| Annunciator | 显示 10 个舰船警示灯之一 |
| Boost | 显示推进器 boost 输出/余量/临界状态 |
| Master Mode / Operator Mode / Quantum Drive | 主模式、座位操作模式、量子引擎状态并可切换 |
| Flight Instrument | 航向/速度/高度/雷达高度/垂直速度/大气密度 |
| Ship Status | 护盾、船体、氢燃料、量子燃料及告警 |
| Pilot / Mission / Navigation | CrimeStat、玩家名、追踪合约、当前位置层级 |
| Profile Navigation | 在 PilotDeck 场景页面间切换 |
| Game | 连接/游戏状态或帧率（需 `debug.displayinfo`） |

带旋钮的 StreamDock（如 N4 Pro / N4 / M3）还可使用 7 个旋钮动作（`Controllers: ["Knob"]`，旋钮屏通过 `setImage` 显示）：

| 旋钮动作 | 显示/作用 |
| --- | --- |
| Flight Instruments（`encoder-instruments`） | 航向/速度/高度/雷达高度/垂直速度/大气等仪表拨盘 |
| Ship（`encoder-ship`） | 护盾、船体、燃料、武器预设与对抗措施 |
| Navigation（`encoder-navigation`） | 位置层级与量子航行 |
| Mission（`encoder-mission`） | 追踪合约与目标 |
| Pilot（`encoder-pilot`） | 玩家名、CrimeStat 与法律状态 |
| Master Mode（`encoder-master-mode`） | 主模式显示与 NAV/SCM/循环切换 |
| Game（`encoder-game`） | 游戏会话状态/帧率/负载/网络 |

## StreamDock 移植差异速览

| 项目 | 上游 StarDeck | 本移植 PilotDeck |
| --- | --- | --- |
| 插件 UUID / 名称 | `com.cloudimperiumgames.stardeck` / StarDeck | `io.github.zaphireliu.pilotdeck` / PilotDeck |
| 目标设备 | Elgato Stream Deck 全家桶（含 + 旋钮） | 主要目标 StreamDock M18（DeviceType 7 = SDM18，15 个 Keypad 动作）；另声明 7 个 Knob 动作供带旋钮 StreamDock 使用（未内置旋钮设备 Profile） |
| 清单 | Elgato `manifest.json`（无扩展名图片路径、Encoder 动作） | StreamDock `manifest.json`（`.png` 路径、图标、`CodePath`+`CodePathWin`、`Profiles[].AutoInstall`、`Controllers: ["Knob"]`） |
| Profile | `.streamDeckProfile` ZIP（嵌套 `Profiles/<页面>/manifest.json`） | `.streamDockProfile` ZIP（根 `manifest.json` + `profiles/<uuid>.sdProfile/manifest.json` + `Images/`） |
| 切换 Profile | profile `profiles/<name>`，page 从 0 开始 | profile `<name>.streamDockProfile`，page 从 1 开始 |
| `setImage` | 可发文件路径；`null` 清空 | 发 base64 data URL；路径/清空在发送前转换 |
| 旋钮/触摸条/反馈布局 | 支持 `setFeedback` / `setFeedbackLayout` / 布局 JSON | StreamDock 无这些事件：旋钮屏用 `setImage` 绘制面板；`touchTap` / `touchEvent` 坐标按 `width`/`height` 的等比适配反算回 200×100 设计坐标 |
| 二进制/包 | `sc-streamdeck.exe` / `.streamDeckPlugin` | `pilotdeck.exe` / `<uuid>.sdPlugin`（ZIP 含同名文件夹） |

完整说明见 [docs/PORTING.md](docs/PORTING.md)。

## 目录

```text
sc-stream-dock/
├── README.md                 # 本文件（项目入口）
├── Cargo.toml                # Rust 工作区
├── crates/
│   ├── sc-streamdeck/        # 插件主体（按键渲染、游戏任务、出站队列、PI 逻辑）
│   ├── sd-protocol/          # 宿主（Stream Deck / StreamDock）WebSocket 协议
│   ├── sc-telemetry-proto/   # 遥测 proto 与生成类型（与官方 SDK sc-5.0.4 一致）
│   ├── sc-telemetry-client/  # 遥测连接/重连/动作触发客户端
│   ├── sc-field-catalog/     # 遥测字段目录与格式化（字段数据见同仓库文档）
│   └── sc-telemetry-mock/    # 假游戏服务（测试）
├── xtask/                    # 代码生成/美术生成/打包（含 streamdock.rs 转换器）
├── io.github.zaphireliu.pilotdeck.sdPlugin/  # 生成的插件包目录（含静态 PI 与布局源文件）
├── profiles.toml / profiles/m18.toml         # M18 场景页面布局数据
├── actions.toml / assets.toml / presets.toml / assistant.toml
├── tools/                    # 品牌徽标、CIG 图标素材（见许可注意）
└── docs/                     # 移植说明、安装与验证、StreamDock 协议摘要
```

## 构建

前置：Rust 1.95+、`protoc`；Windows 构建需要 VS C++ Build Tools；Linux/WSL 交叉编译需 `cargo-xwin` + `clang`/`lld`（见上游文档与 [docs/PORTING.md](docs/PORTING.md)）。

```bash
# 首次：生成 manifest/Profile 骨架 → 生成占位图与品牌/动作美术 → 再次生成（把按键图打进 Profile）
cargo xtask generate || true
cargo xtask placeholder-art
cargo xtask brand-art
cargo xtask ann-art
cargo xtask asset-art
cargo xtask generate
cargo xtask package          # 构建 pilotdeck.exe 并生成 dist/io.github.zaphireliu.pilotdeck.sdPlugin
```

测试：

```bash
cargo test --workspace
```

> 本机 WSL 环境为编译 `xtask` 的 `freetype-sys` 临时设置了 `C_INCLUDE_PATH`（指向 cargo 缓存里的 zlib 头文件）；正常安装 `zlib1g-dev` 或使用 Windows 构建即可避免。

## 安装到 StreamDock（Windows 宿主机）

1. 确保 StreamDock 应用已安装（`3.10.188.226` 或更新；目标机为 `3.10.206.1103`）。
2. 将 `io.github.zaphireliu.pilotdeck.sdPlugin` 整个文件夹复制到：
   `%APPDATA%\HotSpot\StreamDock\plugins\io.github.zaphireliu.pilotdeck.sdPlugin\`
   （或双击 `dist/io.github.zaphireliu.pilotdeck.sdPlugin` 安装包）。
3. 重启 StreamDock；首次安装会自动导入内置场景 `PilotDeck M18.streamDockProfile`（设备类型 7 = M18）。
4. 在游戏内开启 **Options → Comms, FOIP, VR & Head Tracking → Game Telemetry（及 Game Telemetry Actions）**，复制 passphrase；插件默认会从游戏 `attributes.xml` 自动读取口令，也可在任意 PilotDeck 键的 **Global Plugin Settings** 中手动粘贴。
5. 详见 [docs/INSTALL.md](docs/INSTALL.md)。

## 文档

| 文档 | 内容 |
| --- | --- |
| [docs/PORTING.md](docs/PORTING.md) | 移植范围、协议差异、代码改动、构建/打包、测试结果、实机验证清单、已知限制 |
| [docs/STREAMDOCK_PROTOCOL_NOTES.md](docs/STREAMDOCK_PROTOCOL_NOTES.md) | 本移植依赖的 StreamDock 插件协议要点与与 Elgato SDK 的差异 |
| [docs/I18N.md](docs/I18N.md) | 中英文本地化：`i18n/*.toml` 与 `ui.toml`、提取/校验、语言设置、思源黑体子集与剩余范围 |
| [docs/INSTALL.md](docs/INSTALL.md) | 安装、升级、卸载、调试、常见问题 |
| [docs/UPSTREAM_README.md](docs/UPSTREAM_README.md) | 上游 StarDeck v1.0.1 README 原文存档 |

## 许可、署名与修改说明

- 本工程是 StarDeck 的非官方移植（fork），沿用上游 **Star Citizen Developer Terms and Licence**（见 `LICENSE`、`LICENSES/`、`NOTICE`、`TRADEMARKS.md`）。许可证与声明文件保留原样；本 README 与 `docs/PORTING.md` 列出了修改内容。
- Star Citizen、StarDeck 等是 Cloud Imperium Games 的商标；本移植使用独立名称 **PilotDeck** 与自有徽标，并声明非官方、未获 RSI/CIG 认可或支持。
- 仅可用于免费、非商业的 Star Citizen 项目；仅可由玩家主动操作触发游戏动作；遥测数据留在本机（详见 `LICENSE`、`LICENSES/` 与 `NOTICE`）。
- 汉化文本来源/参考：SC汉化组，遵循协议 CC BY-NC-SA 4.0
- **图标素材注意**：`tools/sc-icons/` 是 CIG 游戏 UI 图标，已在 `.gitignore` 中排除、不进入版本控制；本地生成完整按键美术时需自行准备该目录。其使用与再分发须遵循 `tools/sc-icons/LICENSE.md`、`LICENSES/LicenseRef-CIG-Assets.txt` 与 `NOTICE` 中的声明。
