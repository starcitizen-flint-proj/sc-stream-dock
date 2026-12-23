# StarDeck → StreamDock（PilotDeck）移植说明

> 记录把官方 `StarDeck` v1.0.1（Elgato Stream Deck 插件，Rust）移植到 Mirabox StreamDock（目标 M18）的范围、协议差异、代码改动、构建打包方式与验证清单。最后修改时间：2026-12-19。

## 1. 基线与许可证

- 上游：`cig-oss/sc-stardeck-plugin` v1.0.1（commit `8e7c47f`，2026-12-19 抓取）。
- 上游插件名 **StarDeck** 与 UUID `com.cloudimperiumgames.stardeck` 是 CIG 品牌；按 `TRADEMARKS.md` / `LICENSE` 第 3 条，fork 必须换名并标注非官方。
  - 本移植名称：**PilotDeck**（项目目录名为 `sc-stream-dock`，插件市场名不占用 StarDeck/CIG 名称）。
  - 新 UUID：`io.github.zaphireliu.pilotdeck`；包目录 `io.github.zaphireliu.pilotdeck.sdPlugin`；二进制 `pilotdeck.exe`。
  - 新徽标：`tools/brand/pilotdeck_emblem.svg`（替换上游 `stardeck_emblem.svg`）。
  - `LICENSE`、`NOTICES`、`LICENSES/`、`TRADEMARKS.md` 等法律文件保留上游原文；本文件与 README 说明修改内容。
- **CIG 游戏图标素材**：上游 `tools/sc-icons/` 含 CIG UI 图标（按上游许可不得随 fork/社区构建再分发）。为了在本机复现完整按键美术，本工程暂时保留了该目录；**公开/分发前必须移除**（详见 §7）。

## 2. 移植目标设备（来自 `StreamDockInfo` 调查资料）

| 项目 | 值 |
| --- | --- |
| 设备 | Mirabox Stream Dock **M18V3 E**（USB `6603:1012`，固件 `V3.M18V3_E_HXJDF.03.021`） |
| 应用 | StreamDock `3.10.206.1103`（Qt 5.15.2 + CEF）；传给插件的 `application.version` 为 `3.10.188.226` |
| 按键 | 15 个 64×64 LCD 键（5 列 × 3 行，`Controllers: ["Keypad"]`） |
| 其他 | 3 个底部固定导航键（不可编程）、24 颗 RGB LED；**无旋钮、无触摸屏** |
| 注册信息 | `devices[] = { name: "M18V25E", size: {columns:5, rows:3}, type: 7 }` |
| 插件通信 | 本机 WebSocket，注册参数 `-port <port> -pluginUUID <uuid> -registerEvent registerPlugin -info <JSON>`（编译型 exe 原生支持） |
| 插件 API | 兼容 Elgato 的 `connectElgatoStreamDeckSocket` / 事件 JSON；`setImage` 接受 PNG/JPG/GIF/SVG 的 base64 data URL |

参考资料：`StreamDockInfo` 调查报告、`mirabox-docs`（官方 `sdk.key123.vip` 离线镜像）、`StreamDock-Plugin-SDK`、`StreamDock-Plugin-Builder`、社区实现 `Dock-Bridge` / `StreamDockBridge`（用于核对 `.streamDockProfile` 结构）。

## 3. 保留不变的部分

- **遥测与动作协议**：`sc-telemetry-proto`、`sc-telemetry-client`、`sc-telemetry-mock`、`sc-field-catalog` 原样保留（与官方 Star Citizen SDK `sc-5.0.4` 源码一致）；不修改端口、认证、字段格式。
- **插件运行架构**：单进程 Rust，`main.rs` 注册后启动 writer、`DeckHandle`、`Plugin`、`Outbox` 合帧器；按键渲染（144×144 PNG/SVG data URL）、每键 digest 去重、500 msg/s 限速、75 ms tick、5 s STALE 检测、OFFLINE/死亡红晕、演示模式等全部保留。
- **全部 15 个 Keypad 动作**（Trigger / State Toggle / Gauge / Boost / Master Mode / Operator Mode / Quantum Drive / Navigation / Mission / Flight Instrument / Pilot / Ship Status / Page Navigation / Annunciator / Game）及其 Property Inspector 设置页、全局设置（口令、host/port、发射上限、自动切页规则、主题等）；**以及全部 7 个旋钮动作**（`encoder-master-mode` / `encoder-instruments` / `encoder-navigation` / `encoder-game` / `encoder-mission` / `encoder-pilot` / `encoder-ship`），在 StreamDock 清单中声明为 `Controllers: ["Knob"]`。
- 自动从 `attributes.xml` 读取游戏口令、`ApplicationsToMonitor` 监控 `StarCitizen.exe`/`StarCitizenDev.exe`、口令拒绝后停止重试等行为不变。

## 4. 改动清单

### 4.1 协议层（`crates/sd-protocol`）

| 改动 | 原因 |
| --- | --- |
| `DeviceType` 常量为 `STREAMDOCK_M18 = DeviceType(7)` / `is_streamdock_m18()`，`Display` 输出 `StreamDock M18` | StreamDock 的 `DeviceOriginType::SDM18 = 7`；与 Elgato 的 7（Stream Deck +）语义冲突，旧代码会把 M18 误认成带旋钮的 Plus |
| 注册、入站/出站事件结构保持不变 | StreamDock 协议与 Elgato 高度兼容：同名的 `registerPlugin`、`willAppear`/`keyDown`/`keyUp`/`didReceiveSettings`/`willDisappear`/`propertyInspectorDidAppear`、`setImage`/`setTitle`/`setState`/`setSettings`/`setGlobalSettings`/`getGlobalSettings`/`sendToPropertyInspector`/`showOk`/`showAlert`/`switchToProfile`/`logMessage`/`openUrl` |
| 控制器与触摸事件扩展 | `Controller` 新增 `Knob` / `Card` / `Information` / `SecondaryScreen`（`is_dial()` 同时识别 `Encoder` 与 `Knob`）；事件 `willAppear`/`didReceiveSettings`/`keyDown`/`keyUp`/`touchTap`/`titleParametersDidChange` 保留 SDKVersion 3 的 `width`/`height`；新增 `touchEvent` 入站事件（`TouchEventPayload`） |
| 测试更新为 `STREAMDOCK_M18` | 跟随常量改名 |

说明：StreamDock 文档没有 `setFeedback` / `setFeedbackLayout` / `setTriggerDescription`；旋钮屏改为用 `setImage` 逐实例绘制。`getConfigurationContext` / `invokeMethod` 等 Stream Deck 8 AI 事件 StreamDock 不会发，保留为不触发的死路径。

### 4.2 清单（`xtask/src/manifest.rs`）

- 插件标识：`PLUGIN_UUID = io.github.zaphireliu.pilotdeck`、`PLUGIN_NAME = PilotDeck`、`CODE_PATH_WIN = pilotdeck.exe`；新增 `CodePath`（与 `CodePathWin` 相同），StreamDock 模板/文档要求。
- `Software.MinimumVersion = "3.10.188.226"`（内置 Node/SDKVersion 3 的最低版本；目标机为 3.10.206.1103）。
- 图片路径改为带 `.png` 扩展名（StreamDock 文档/模板约定），`image_paths()` / `check_art` / `placeholder-art` 同步适配。
- 声明全部 **22 个动作**：15 个 Keypad 动作输出 `Controllers: ["Keypad"]`，7 个旋钮动作输出 `Controllers: ["Knob"]`（`Controller::Encoder` 序列化为 StreamDock 的 `Knob`）；仍不输出 Elgato 8 AI 的 `Description`/`SettingsSchema`/`DisableAutomaticStates` 及 Elgato `Encoder` 布局/触发描述字段。动作图标补齐 22 个，`placeholder-art` 生成对应旋钮占位图。
- `Profiles[]`：`Name = "PilotDeck M18.streamDockProfile"`、`DeviceType = 7`（StreamDock `DeviceOriginType::SDM18`）、`ReadOnly=false`、`DontAutoSwitchWhenInstalled=true`、`AutoInstall=true`。
- `Author` 改为 `PilotDeck contributors (unofficial port; based on StarDeck by Cloud Imperium Games)`；`Description` 标注 unofficial StreamDock port。

### 4.3 设备/场景数据（`profiles.toml`、`profiles/m18.toml`）

- 设备注册表只保留 `[[device]] id = "m18"`：`label="StreamDock M18"`、`keys=15`、`5×3`、`model="20GBA9901"`、`profile_device_type=7`、`device_type=7`。
  - `20GBA9901` 与 `M18V25E` 正是 StreamDock 实际 M18 profile 的 `DeviceModel`/`DeviceUUID`（见 StreamDockInfo）。
- `profiles/m18.toml` 基于上游 `profiles/mk2.toml`（同是 5×3、15 键、7 个页面：Flight/Ship/On Foot/Social/Mining/Salvage/Scanning = PILOT/SHIP/SELF/SOCIAL/MINE/SALV/SCAN），`name = "PilotDeck M18"`、`deck = "m18"`。
- 旧的其他 Elgato 设备 TOML 不再引用并已删除。
- 运行时的自动切页仍由 `ProfileSupervisor` 按 `sd_profile` / `sd_page` 设置追踪；`switchToProfile` 的 profile 标识由 `profiles::manifest_name(profile)` 生成为 `<name>.streamDockProfile`。

### 4.4 StreamDock Profile 生成（新增 `xtask/src/streamdock.rs`）

上游 `profiles.rs` 继续负责把 deck 数据推导成页面动作（设置派生、图标、页面顺序、`sd_page`/`sd_profile` 注入）；新增转换器把它转成 StreamDock 格式：

- 每个场景产出根目录 `PilotDeck M18.streamDockProfile`（ZIP 字节，无外层文件夹包装），以及显式目录条目（StreamDock 默认场景包的做法）。注意 StreamDock 以插件根目录为基准解析 `Profiles[].Name`，所以归档必须放在根目录而不是 `profiles/` 子目录。
- ZIP 内容：

  ```text
  manifest.json                         # 根：Actions 为空，DeviceModel/DeviceUUID/Name/Pages/Version
  Images/<action>-<state>.png           # 扁平按键图片（来自 bundle 的 imgs/key/）
  profiles/<page-uuid>.sdProfile/
      manifest.json                     # 每页：Actions（"列,行" -> 动作）, DeviceModel, DeviceUUID, Name:"", Version:"1.0"
  ```

- 根 `manifest.json` 示例字段：`DeviceModel="20GBA9901"`、`DeviceSerialNumber=""`、`DeviceUUID="M18V25E"`、`Version="1.0"`、`Pages.Current` = 第一页文件夹名、`Pages.Pages` = 全部页面文件夹名（带 `.sdProfile` 后缀）。
- 根 `manifest.json` 还必须写入 `InstalledByPluginUUID="io.github.zaphireliu.pilotdeck"` 与 `PreconfiguredName="PilotDeck M18.streamDockProfile"`。缺少这两个字段时，宿主虽然能导入场景，但会把插件发起的 `switchToProfile` 拒绝为 `plugin profile is not installed`。
- 每页 `Actions[slot]` 字段：`ActionID`（稳定派生的实例 ID）、`Controller:"Keypad"`、`Name`、`Settings`（含 `sd_page`、`sd_profile` 及其他插件设置）、`State:0`、`States:[{Image,ShowTitle,TitleAlignment:"bottom"}]`、`UUID`。
- 转换器在 `generate` 时读取 `plugin_dir()/imgs/key/*.png` 复制到 `Images/`；首次 `generate` 时美术未生成会跳过图片（生成命令的 `check_art` 会失败提醒），生成美术后再跑一次 `generate` 即包含图片。

### 4.5 运行时适配（`crates/sc-streamdeck`）

| 文件 | 改动 |
| --- | --- |
| `src/streamdock_compat.rs`（新增） | 在 WebSocket 出站前改写 `setImage`：`ImageSource::Path(p)` 从插件可执行文件所在目录（`.sdPlugin` 根）读取 PNG 并转成 `data:image/png;base64,...`；`ImageSource::Clear`（Elgato 的 `null`）转成 1×1 透明 PNG data URL；缺失文件也回退透明图。原因：StreamDock `setImage` 只接受 base64 图像数据，不认路径与 null。 |
| `src/keys/instruments.rs` | 拨盘不再发 `setFeedback`，改为 `Outbound::set_image` 发送 PNG data URL；`panel_for(key)` 取 StreamDock 事件下发的 `width`/`height`（缺失时回退 200×100）；`logical_tap(key, size, tap)` 把 `touchTap`/`touchEvent` 的实际像素坐标按等比适配反算回 200×100 设计坐标供各拨盘命中标签页。 |
| `src/render.rs::png_image_dial_fitted` | 将 200×100 拨盘 SVG 按目标面板尺寸等比缩放、居中光栅化（例如 N4 Pro 旋钮屏 176×112），死亡红框/STALE 标记按实际面板尺寸绘制。 |
| `src/deck.rs` | `willAppear`/`didReceiveSettings` 读取 `controller` 与 `width`/`height` 并保存到 `KeyInstance.panel`；Knob 事件（`dialRotate`/`dialDown`/`dialUp`/`touchTap`/`touchEvent`）进入编码器状态机；`touchEvent` 仅对拨盘动作生效，避免干扰 Card/触摸条普通按键；日志对 `Knob` 与 `Encoder` 同样记录原始事件。 |
| `src/keys/encoder.rs` | `is_encoder_surface` 识别 `Controller::is_dial()`（`Encoder` 与 `Knob`）；`gesture` 将 `touchEvent` 的 `up` 阶段映射为 `Tap`；`DialRotatePayload` 等兼容可选 `width`/`height`。 |
| `xtask/src/assistant.rs` | Assistant schema 校验/生成只针对非 `.encoder-` 动作（StreamDock 不提供 Assistant 事件），与运行时 `assistant::load_all` 的过滤保持一致。 |
| `src/deck.rs::spawn_writer` | 序列化前调用 `streamdock_compat::adapt_outbound`。 |
| `src/deck.rs::send_switch` | `switchToProfile` 的 `page` 改为 **1-based**（`switch.page + 1`）；StreamDock 0/负数/缺失都表示目标场景默认页。 |
| `src/profiles.rs` | `manifest_name(profile) = profile + ".streamDockProfile"`（与清单 `Profiles[].Name` 完全一致）；保留零基索引的 `page_target`/`PageView` 内部模型。 |
| `src/keys.rs` 等 | 仅 UUID 前缀/品牌字符串替换；动作逻辑不变。 |
| `propertyinspector/pi.js` / `pi.html` | 标题与文案改为 PilotDeck / StreamDock；`DECK_KINDS = { "7": "StreamDock M18" }`；PI 仍通过 `connectElgatoStreamDeckSocket(...)` 注册（StreamDock 兼容）。 |

### 4.6 打包（`xtask/src/package.rs`）

- 编译目标：`x86_64-pc-windows-msvc` 的 `--bin pilotdeck`。
- 输出：`dist/io.github.zaphireliu.pilotdeck.sdPlugin` —— 按 StreamDock 安装格式：ZIP 字节、文件名与内部唯一顶层文件夹同名（`io.github.zaphireliu.pilotdeck.sdPlugin/...`）、无 `.zip` 后缀；清单 `Version` 自动追加时间戳构建号。
- 手动安装也可直接复制 `io.github.zaphireliu.pilotdeck.sdPlugin/` 到 `%APPDATA%\HotSpot\StreamDock\plugins\`。

## 5. 构建与验证

### 5.1 构建命令

```bash
# 首次（顺序来自上游 README，并补充美术→再生成）
cargo xtask generate || true
cargo xtask placeholder-art
cargo xtask brand-art
cargo xtask ann-art
cargo xtask asset-art
cargo xtask generate
cargo xtask package

# 之后只改数据/主题时
cargo xtask generate && cargo xtask package
```

工具链要求：Rust 1.95+、`protoc`；本机 Linux 交叉编译需 `cargo-xwin` + `clang`/`lld`（并 `rustup target add x86_64-pc-windows-msvc`）；Windows 需 VS C++ Build Tools。`freetype-sys`（仅 xtask 生成美术/占位图用到）需要 C 编译器与 zlib 头文件。

### 5.2 本机已完成的验证（Linux / WSL2）

- `cargo check --workspace --all-targets` 通过（编译 `xtask` 的 `freetype-sys` 时通过 `C_INCLUDE_PATH` 指向 cargo 缓存中的 `zlib.h`；未修改工程源码）。
- `cargo test --workspace` 结果见本节末尾的“最近一次测试记录”。
- `cargo xtask generate` 产出与 `io.github.zaphireliu.pilotdeck.sdPlugin/manifest.json`、插件根目录 `PilotDeck M18.streamDockProfile`（zip）已人工核对结构。
- **未完成**：Windows 二进制交叉编译与实机运行（本机无 `clang`/`lld`/`cargo-xwin`/Windows 链接环境；目标机验证需用户按 §6 执行）。

### 5.3 最近一次测试记录（2026-12-19，WSL2 Linux）

- 环境：Rust/Cargo `1.95.0`、`protoc 29.3`（Linux x86_64）；cargo 源使用 rsproxy 镜像；为 `freetype-sys` 设置 `C_INCLUDE_PATH` 指向 cargo 缓存中的 `zlib.h`。
- `cargo check --workspace --all-targets`：通过。
- `cargo test --workspace --no-fail-fast`：**1350 passed / 0 failed / 3 ignored**（`sc-field-catalog`、`sc-telemetry-*`、`sd-protocol`、`sc-streamdeck` 单元与集成测试、`xtask` 单元/快照/美术/Profile/Property Inspector 测试）。
- 已按 StreamDock 语义更新的测试/资产：
  - `sc-streamdeck` 单元与集成测试：M18（DeviceType 7）页面列表与 `switchToProfile` 1-based 页码期望；`setImage` 路径/清空兼容后的 data URL 断言；15 个 Keypad + 7 个 Knob 动作的清单/设置/PI 校验；拨盘以 `setImage` 出图、StreamDock Knob `width=176`/`height=112` 旋钮屏出图尺寸与 `logical_tap` 坐标映射测试。
  - `sd-protocol` 新增 StreamDock Knob `willAppear`（`controller: "Knob"` + `width`/`height`）、`touchTap`、`touchEvent` 解析测试。
  - 移除 Elgato 专有测试：`encoder_layout.rs`、`assistant_seam.rs`（AI Assistant 字段已不在 StreamDock 清单中）；`deckview` 未移植并已移除。
  - 新徽标/新增旋钮占位图导致变化的黄金图：`crates/sc-streamdeck/tests/golden/game_*.png` 与 `xtask/tests/art_pixels.txt` 已用 `UPDATE_GOLDENS=1` 重签。
  - 旧 `xtask/tests/snapshots/` 静态快照被 StreamDock 版的渲染/落盘一致性、确定性测试取代。
- 生成链验证：`generate` → `placeholder-art` → `brand-art` → `ann-art` → `asset-art` → `generate` 全部成功；产出 `manifest.json`（22 动作：15 Keypad + 7 Knob、`CodePath/CodePathWin=pilotdeck.exe`、`Software.MinimumVersion=3.10.188.226`、`Profiles=[PilotDeck M18.streamDockProfile DeviceType=7 AutoInstall=true ReadOnly=false]`）与插件根目录 `PilotDeck M18.streamDockProfile`（ZIP 含根 `manifest.json`、7 个 `profiles/<uuid>.sdProfile/manifest.json`、21 张 `Images/*.png`，每页 12–15 个 Keypad 动作，`Settings` 带 `sd_page`/`sd_profile`）。
- 2026-12-19 Windows 实机安装发现：StreamDock `3.10.206.1103` 的 `installBundledPluginProfiles` 以插件根目录为基准查找 `Profiles[].Name`，归档放在 `profiles/` 子目录会报 `plugin profile not found` 且不生成内置场景；改为根目录后应用自动导入场景并写入 `PreconfiguredName="PilotDeck M18.streamDockProfile"`、`InstalledByPluginUUID=io.github.zaphireliu.pilotdeck`。
- `cargo fmt --check` 未执行（minimal 工具链未安装 rustfmt 组件）。
- **未完成**：Windows 目标构建（`cargo xwin`/MSVC 链接）与实机验证。

### 5.4 Windows 实机验证（2026-12-22，StreamDock 3.10.206.1211，M18V3 E）

- 本机 Windows 使用 Rust 1.100.1 + MSVC Build Tools 成功构建 `pilotdeck.exe` 与 `dist/io.github.zaphireliu.pilotdeck.sdPlugin`；`cargo test -p xtask` 148 项通过。
- 首次导入发现：命令行导入 `.streamDockProfile` 后，场景 manifest 缺少 `InstalledByPluginUUID` 与 `PreconfiguredName`，属性面板 Install 发送 `switchToProfile` 被宿主拒绝，日志为 `plugin profile is not installed`。在 `xtask/src/streamdock.rs` 的根 `manifest.json` 写入这两个字段后，重新生成、打包、导入，Install 切页成功：宿主日志出现 `onSwitchToProfile ... "PilotDeck M18.streamDockProfile" 3`，当前页变为第 3 页。
- 实机确认：插件进程注册成功；7 页场景与每页 12–15 键可见；15 键由插件渲染；Demo mode = Fake data 时键面持续显示模拟遥测；切回 Off 后恢复 OFFLINE。
- 尚未验证：真实 Star Citizen 遥测连接、口令读取与按键触发游戏动作。

## 6. 实机验证清单（Windows + M18）

1. **安装识别**：复制插件目录（或双击 dist 包）后重启 StreamDock；确认动作列表中 `PilotDeck` 分类出现 15 个 Keypad 动作，并在带旋钮设备（N4 Pro/N4/M3 等）上出现 7 个 Knob 动作；确认 `%APPDATA%\HotSpot\StreamDock\plugins\io.github.zaphireliu.pilotdeck.sdPlugin\manifest.json` 为最新版本。
2. **内置场景自动导入**：首次安装后左侧场景列表出现 “PilotDeck M18”；打开后应有 7 个页面（PILOT/SHIP/SELF/SOCIAL/MINE/SALV/SCAN），每页 15 键布局。
3. **注册与调试**：插件启动参数被应用传入 `-port/-pluginUUID/-registerEvent/-info`；`http://localhost:<DevToolsActivePort>` 可见 PI 页面；进程列表出现 `pilotdeck.exe`；宿主日志有插件注册行（`pilotdeck 1.0.1.0 registered as io.github.zaphireliu.pilotdeck`）。
4. **口令**：
   - 默认（`passphrase_from_game=true`）：运行游戏后在插件日志看到 `passphrase read from the game profile (...)`，或 Game 键显示在线；若读不到，在 Global Plugin Settings 粘贴口令后应能连上。
   - 错误口令：游戏日志提示被拒，Game 键显示口令被拒状态且不刷屏重试；换成正确口令后恢复。
5. **按键渲染**：进入游戏后各键应显示实时值/图标（144×144 下采样到 64×64）；若出现路径图片未显示，检查 `streamdock_compat` 是否用对了 exe 目录（插件目录内 `imgs/fallback`、`imgs/derived`、`imgs/ann` 是否存在）。
6. **按键触发**：按 Trigger/State Toggle 键（如起落架）只触发一次动作；危险动作（`hold_to_confirm`）按住 1.5 s 才触发；`v_invoke_ping` 等 holdable 动作按住松开行为正确；失败时 `showAlert` 可见。
7. **按键事件**：按下/释放不双触发；Profile Navigation 键可切到目标页（验证 `switchToProfile` 1-based `page` 与 `Profiles[].Name` 匹配）；游戏内切座位/下船时自动切页生效（验证导入场景内动作 `sd_profile/sd_page` 设置是否正确保留在 `Settings` 中）。
8. **全局/单键设置**：选中任意 PilotDeck 键，PI 显示对应设置并在重新选中后保留；`Global Plugin Settings`（口令、host/port、日志级别、主题等）持久化；修改后键面更新。
9. **离线/陈旧/死亡**：关闭游戏 → 键显示 OFFLINE 灰化；暂停/冻结数据 5 秒 → STALE；角色死亡 → 红晕并在重生后清除。
10. **演示模式**：Global Plugin Settings → Demo mode = Fake data，无游戏时 15 键应持续更新。
11. **性能**：观察插件进程 CPU/内存；在界面变化频繁时不应持续超过 500 msg/s 限速（日志会提示饱和）。

> 验证时不要公开分享含口令的日志或 `attributes.xml`。若需要新口令：游戏内 Options → Comms → New Game Telemetry Passphrase → Regenerate。

## 7. 已知限制与后续工作

- **未实机验证**：所有 StreamDock/M18 特定行为（尤其是 `.streamDockProfile` 导入、`switchToProfile` 的 profile 名与页码语义、`setImage` data URL 在 M18 上的表现）目前仅依据官方文档/私库资料与社区逆向实现核对，需在 Windows 宿主机完成 §6。
- **旋钮/触摸条已实现但未实机验证**：7 个旋钮动作已声明为 `Controllers: ["Knob"]`，使用 `setImage` 绘制旋钮屏并按 `width`/`height` 等比适配（如 N4 Pro 的 176×112 旋钮屏）；`dialRotate`/`dialDown`/`dialUp`/`touchTap`（含旧固件用 `dialDown`/`dialUp` 处理触摸屏）与 `touchEvent` 已接入现有拨盘状态机。**未内置带旋钮设备的场景 Profile**（`profiles.toml` 仍只有 M18）：在 N4 Pro/N4/M3 上需要手动把旋钮动作拖到旋钮位；自动切页/内置场景暂不支持这些设备。触摸条（N4 Pro Touch Bar 模式 / Card 宽屏）只解析了 `touchEvent`，没有专门的布局/Profile。
- **文件夹（openchild）**：`xtask/streamdock.rs` 不处理 Elgato 的 `com.elgato.streamdeck.profile.openchild`/`backtoparent` 动作；M18 内置场景不含文件夹。若未来 deck 布局含文件夹，需要映射到 `com.hotspot.streamdock.profile.openchild` 并生成嵌套子 profile。
- **Profile 归档格式**：当前按官方默认场景包与社区工具（Dock-Bridge / StreamDockBridge）核对采用“根 manifest `Actions:{}` + 全部页面放 `profiles/<uuid>.sdProfile/` + 显式目录条目”；若实机导入不识别，需对照实机导出的 `.streamDockProfile` 微调字段（`Pages.Current`、`Pages.Pages`、页面 `Name` 等）。
- **`setImage` 的 Clear**：映射为透明 1×1 PNG，而不是恢复清单默认状态图；个别使用 “Stream Deck image (set in the app)” 样式的 Trigger 键在清空时可能短暂空白（随下一帧绘制恢复）。实机可观察是否需要改成恢复 `States[0].Image`。
- **`logMessage`**：StreamDock 把它写到调试窗口/日志；插件日志不再出现在 `%APPDATA%\Elgato\StreamDeck\logs\StreamDeck.log`，请在 StreamDock 日志目录或调试窗口查看。
- **CIG 图标再分发**：见 §1；公开前需清理 `tools/sc-icons` 及派生资源。
- **`deckview` 浏览器模拟器**：上游的 `deckview/` 只读 Elgato 格式 profile，未移植，已从本工程移除。
- **SC 遥测接口版本**：内置 crates 与官方 SDK `sc-5.0.4`（Alpha 5.0.0，schema v1）一致；游戏升级后从对应 SDK 标签同步四个 crates 与 proto 并重新生成。

## 8. 来源与参考

- 官方 StarDeck 仓库：<https://github.com/cig-oss/sc-stardeck-plugin>（v1.0.1）
- 官方 Star Citizen SDK：<https://github.com/cig-oss/starcitizen-sdk>（`sc-5.0.4`）
- RSI 开发者资源：<https://developers.robertsspaceindustries.com/sc/sdk/5.0.0/>、<https://developers.robertsspaceindustries.com/resources/streamdeck/>
- StreamDock 文档（离线镜像）：`mirabox-docs` 离线镜像（本地资料）（`sdk.key123.vip` 官方文档镜像）
- 设备调查：`StreamDockInfo` 子项目的调查报告（本地资料）
- StreamDock SDK/模板：<https://github.com/MiraboxSpace/StreamDock-Plugin-SDK>、<https://github.com/MiraboxSpace/StreamDock-Plugin-Builder>
- 协议/Profile 结构核对：`feletoch/Dock-Bridge`（`engine/read.py`、`engine/write.py`）、`cmarabate/StreamDockBridge`（`scripts/packageCleanProfile.js`）
