# 安装、调试与卸载（Windows + StreamDock M18）

> 面向玩家/测试者的操作指南。最后修改时间：2026-12-19。

## 1. 准备

- Windows 10 或更新；Mirabox StreamDock 客户端 `3.10.188.226` 或更新（目标 M18 设备）。
- Mirabox StreamDock M18（5×3 键，无旋钮）；带旋钮型号（如 N4 Pro / N4 / M3）可使用 7 个旋钮动作（需手动拖到旋钮位，本安装包目前只内置 M18 场景）。
- Star Citizen 版本包含遥测服务（Alpha 5.0.0 / 官方 SDK `sc-5.0.4` 对应）。

## 2. 安装插件

### 方式 A：双击安装包（推荐）

1. 取得构建产物 `dist/io.github.zaphireliu.pilotdeck.sdPlugin`（ZIP 字节，文件名为插件目录名，**不要**自己加 `.zip` 后缀）。
2. 双击该文件，StreamDock 会自动导入插件（需要客户端版本支持 `.sdPlugin` 双击导入；旧版请用方式 B）。
3. 重启 StreamDock（若未自动重启）。

### 方式 B：手动复制

1. 退出 StreamDock。
2. 将整个 `io.github.zaphireliu.pilotdeck.sdPlugin` 文件夹复制到：
   `%APPDATA%\HotSpot\StreamDock\plugins\io.github.zaphireliu.pilotdeck.sdPlugin\`
   （文件夹内应直接看到 `manifest.json`、`pilotdeck.exe`、`imgs/`、`propertyinspector/`、`profiles/`）。
3. 启动 StreamDock。

### 安装后检查

- 动作列表中应出现 **PilotDeck** 分类，包含 15 个按键动作（Trigger Action、State Toggle、Gauge、Boost、Master Mode、Operator Mode、Quantum Drive、Navigation、Mission、Flight Instrument、Pilot、Ship Status、Profile Navigation、Annunciator、Game）；连接带旋钮设备时还会出现 7 个旋钮动作（Flight Instruments、Ship、Navigation、Mission、Pilot、Master Mode、Game）。
- 场景列表中自动出现 **PilotDeck M18**（设备类型 M18 的内置场景，7 个页面：PILOT/SHIP/SELF/SOCIAL/MINE/SALV/SCAN）。
- 若没有自动导入：可在 StreamDock 中切到任意场景，再拖入 PilotDeck 动作；或确认 `manifest.json` 的 `Profiles` 项存在且文件位于插件根目录 `PilotDeck M18.streamDockProfile`（StreamDock 以插件目录为基准解析 `Profiles[].Name`，不会去 `profiles/` 子目录找）。

## 3. 开启游戏遥测

游戏内 **Options → Comms, FOIP, VR & Head Tracking**：

1. **Game Telemetry** = **Yes**（必须）；
2. **Game Telemetry Actions** = **Yes**（要按键触发动作时必须）；
3. **Game Telemetry Debug Info** = **Yes**（可选，Game 键显示帧率/调试信息需要）；
4. 点击 **Game Telemetry Passphrase** 复制口令；或者用 `user.cfg` 自定义口令（见 RSI 官方 Star Citizen SDK 文档 <https://developers.robertsspaceindustries.com/sc/sdk/5.0.0/>）。

插件默认开启 `passphrase_from_game = true`，会尝试读取正在运行的 Star Citizen 频道目录下的
`USER/Client/*/Profiles/default/attributes.xml` 里的 `GameTelemetryPassphrase`。若读取不到（非默认安装路径、权限、非 Windows 等），请在任意 PilotDeck 键的 **Global Plugin Settings** 中手动粘贴口令。**不要把口令发给他人或贴到日志/issue 中。**

## 4. 使用

- 打开场景 “PilotDeck M18”；游戏启动/进入载具后按键实时更新。
- 按键状态：
  - **OFFLINE**：游戏未运行/连不上遥测；灰化。
  - **STALE**：游戏内且未开菜单时连续 5 秒无新帧（游戏冻结重发同一帧）；保留最后值并灰化。
  - **红晕**：角色死亡；重生后清除。
- 自动切页（默认开启）：在驾驶座显示 PILOT、炮手/乘员显示 SHIP（M18 场景只有 7 页，不含 WEP/IFCS）、步行显示 SELF、采矿/打捞/扫描显示对应页面。可在 **Global Plugin Settings → Profiles** 调整延迟、手动翻页保持策略或关闭自动切换。
- 手改页面导航键或底部固定翻页键可翻页；改动在 `Global Plugin Settings` 中保存后生效。
- **Demo mode**（Global Plugin Settings → Demo mode = Fake data）：无游戏时也能看到键面变化，便于验证渲染/安装。

## 5. 调试

- **StreamDock 日志**：`%APPDATA%\HotSpot\StreamDock\logs\log-YYYY-MM-DD-HH-MM-SS.txt`；插件通过 `logMessage` 写入的日志可在其中/调试窗口查看（插件启动时会打印 `pilotdeck <ver> registered as io.github.zaphireliu.pilotdeck`）。
- **CEF 调试**：读取 `%APPDATA%\HotSpot\StreamDock\WebCache\DevToolsActivePort` 的端口，访问 `http://localhost:<port>/` 可查看 Property Inspector 页面与 Console（端口是动态的，不要写死）。
- **日志级别**：在 Global Plugin Settings 将 `log_level` 设为 `debug` 可看到更多连接/渲染/Profile 切换日志；把 `log_level` 设回 `info` 减少噪音。
- **检查插件进程**：任务管理器应出现 `pilotdeck.exe`，命令行带 `-port ... -pluginUUID ... -registerEvent registerPlugin -info ...`。
- **确认 Profile 内容**：解压插件根目录的 `PilotDeck M18.streamDockProfile` 检查 `manifest.json`、`profiles/*.sdProfile/manifest.json` 与 `Images/` 是否齐全（`Images/` 应在执行完美术生成并再次 `generate` 后出现）。

## 6. 更新与卸载

- **更新**：退出 StreamDock → 用新版替换 `%APPDATA%\HotSpot\StreamDock\plugins\io.github.zaphireliu.pilotdeck.sdPlugin\`（或双击新版安装包）→ 重启。若导入场景未更新，可在场景管理里删除旧 “PilotDeck M18” 后重新导入/重装插件。
- **卸载**：退出 StreamDock，删除插件目录；插件全局设置/口令保存在 StreamDock 的应用数据/设置中（随插件移除清理）。

## 7. 常见问题

| 现象 | 排查 |
| --- | --- |
| 动作列表没有 PilotDeck | 目录名/UUID 是否一致；是否重启 StreamDock；`manifest.json` 是否有效 JSON（`python -m json.tool`）；`pilotdeck.exe` 是否在目录中 |
| 插入了按键但一直灰/显示 OFFLINE | 游戏是否开启 Game Telemetry；口令是否正确；游戏是否在 `127.0.0.1:2942`（或插件设置改端口）；是否被防火墙拦截 loopback（一般不会） |
| 键面一直是默认图/不刷新 | 看日志是否有 `setImage` 相关错误；确认 `imgs/` 下资源完整；尝试 Demo mode；`streamdock_compat` 从 exe 所在目录读路径图片，确认 exe 与 `imgs/` 同目录 |
| 按键触发无反应 | 游戏内 **Game Telemetry Actions** 是否 Yes；动作是否在 `ListTriggerableActions` 白名单；`FILTERED`（菜单/过场）、`RATE_LIMITED`（同一动作 200 ms 内重复）等状态会反馈在键上/日志 |
| 自动切页不生效 | 当前显示的是否是导入的 “PilotDeck M18” 场景（动作 Settings 里应含 `sd_profile: "PilotDeck M18"`、`sd_page`）；Global Plugin Settings 中自动切页是否开启；日志是否有 `switching deck ... to profile ... page ...` |
| 口令读取不到 | 非默认安装位置时把 `attributes.xml` 路径情况告诉开发者或用 Global Plugin Settings 手动填；确保口令首尾无空格、仅可打印 ASCII、≤128 字符 |
| 首次 `cargo xtask generate` 报缺图 | 这是预期：先跑 `placeholder-art`/`brand-art`/`ann-art`/`asset-art`，再跑一次 `generate` |
