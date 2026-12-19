# StreamDock 插件协议要点（移植参考）

> 从 `mirabox-docs`（官方 `sdk.key123.vip` 离线镜像）、`StreamDockInfo` 调查资料与社区实现整理的要点，仅覆盖本移植涉及的部分。官方原文见 `mirabox-docs` 离线镜像 `docs/zh-cn/guide/`（本地资料）。最后修改时间：2026-12-19。

## 1. 运行模型

- StreamDock 应用启动时加载 `%APPDATA%\HotSpot\StreamDock\plugins\<uuid>.sdPlugin\manifest.json`，为每个插件启动一个实例（编译型 exe 直接以参数启动）。
- 插件通过本机 WebSocket（`ws://127.0.0.1:<port>`）与主程序通信；`<port>`/`<pluginUUID>`/`<registerEvent>`/`<info>` 由启动参数传入，**不要写死端口**（本机观测过 18618，但会变化）。
- 编译型 exe 与 JavaScript 的 `connectElgatoStreamDeckSocket(inPort, inPluginUUID, inRegisterEvent, inInfo)` 等价；Property Inspector 使用 5 参版本（多 `inActionInfo`）。本移植的 `sd-protocol::PluginArgs` 与 pi.js 都沿用这套注册方式。
- 首个 WebSocket 帧必须注册：`{"event":"registerPlugin","uuid":"<pluginUUID>"}`。

## 2. 与 Elgato Stream Deck 的差异/注意点

| 主题 | Elgato SDK | StreamDock | 移植处理 |
| --- | --- | --- | --- |
| 设备类型枚举 | 0 MK.2, 1 Mini, 2 XL, 7 Stream Deck +, 12 Galleon 等 | `DeviceOriginType`：1 SD293, 2 SD293S, 7 **SDM18**, 10 SDXL, 12 SDMini 等；`-info.devices[].type` / `deviceDidConnect` 使用该枚举 | 设备表只保留 `m18`（type 7），`DeviceType` 显示为 `StreamDock M18` |
| 编码器控制器命名 | `Controllers: ["Encoder"]`，事件 `controller: "Encoder"` | 清单用 `"Knob"`（及 `Card`）；部分事件 payload 仍可能写 `"Encoder"` 或 `"Knob"` | 7 个拨盘动作声明为 `Controllers: ["Knob"]`；`Controller` 同时识别 `Encoder` 与 `Knob` |
| `setImage` | 接受 base64 data URL；也允许文件路径/`null` | 文档/模板使用 PNG/JPG/GIF/SVG base64 data URL；未记载路径/`null` | `streamdock_compat` 把路径读成 PNG data URL，把 `Clear` 替换成透明 1×1 PNG |
| 旋钮反馈布局 | `setFeedback` / `setFeedbackLayout` / `setTriggerDescription` | 文档无这些事件；旋钮屏用 `setImage`（按事件 `width`/`height` 尺寸绘制） | 拨盘直接发 `setImage`（PNG data URL），200×100 设计等比居中到实际面板（如 N4 Pro 176×112）；触摸坐标按同比例反算 |
| `switchToProfile` 的 `profile` | 插件清单 `Profiles[]` 名称（上游用 `profiles/<name>`） | 必须与清单 `Profiles[].Name` 完整值一致（相对插件根目录），省略/空串恢复上次场景 | 清单 `Name` 与运行时都使用 `PilotDeck M18.streamDockProfile` |
| `switchToProfile` 的 `page` | 0 开始；`undefined` 恢复之前页面 | **1 开始**；0/负数/缺失 = 目标场景默认页；大于总页数 = 默认页 | 发送 `page = 内部零基页 + 1` |
| `width`/`height` | SDKVersion 3 起提供 | SDKVersion 3 起提供（键位通常是 108×108；`Card` 区域可变） | 插件本身忽略尺寸固定渲染 144×144，由宿主缩放 |
| PI 注册 | `connectElgatoStreamDeckSocket(...)`，`window.argv` 也可用 | 同名函数/参数，兼容 Elgato | 无需改动注册方式；只改 `DECK_KINDS` 与文案 |
| 位置/路径图片 | `setImage` 路径是相对插件目录 | — | 读取 `current_exe().parent()` 下的文件 |

## 3. 清单（manifest.json）要点（本移植使用）

```json
{
  "Actions": [{
    "UUID": "io.github.zaphireliu.pilotdeck.gauge",
    "Name": "Gauge",
    "Tooltip": "...",
    "Icon": "imgs/actions/gauge.png",
    "Controllers": ["Keypad"],
    "SupportedInMultiActions": false,
    "States": [{ "Image": "imgs/key/gauge-0.png", "Name": "Default", "ShowTitle": false }]
  }],
  "Version": "1.0.1.0",
  "Name": "PilotDeck",
  "Icon": "imgs/plugin.png",
  "Category": "PilotDeck",
  "CategoryIcon": "imgs/category.png",
  "Description": "...",
  "CodePath": "pilotdeck.exe",
  "CodePathWin": "pilotdeck.exe",
  "PropertyInspectorPath": "propertyinspector/pi.html",
  "SDKVersion": 3,
  "Author": "...",
  "OS": [{ "Platform": "windows", "MinimumVersion": "10" }],
  "Software": { "MinimumVersion": "3.10.188.226" },
  "ApplicationsToMonitor": { "windows": ["StarCitizen.exe", "StarCitizenDev.exe"] },
  "Profiles": [{
    "Name": "PilotDeck M18.streamDockProfile",
    "DeviceType": 7,
    "ReadOnly": false,
    "DontAutoSwitchWhenInstalled": true,
    "AutoInstall": true
  }]
}
```

- 图片路径带 `.png`；图标规范：动作图标 40×40、分类图标 48×48、插件/按键 128×128（本插件按键实际渲染 144×144）。
- `Profiles[].Name` 是相对插件根目录的路径/标识，应用按 `<插件目录>/<Name>` 查找预置归档；实测该文件必须放在插件根目录（放 `profiles/` 子目录会导致日志 `installBundledPluginProfiles plugin profile not found`）。导入时写入场景的 `PreconfiguredName`；`switchToProfile` 必须传同一个完整字符串。
- `Profiles[].DeviceType` 用 `DeviceOriginType` 数值（M18 = 7）。

## 4. StreamDock Profile 格式（`.streamDockProfile`）

来自 StreamDockInfo 调查（用户磁盘上的实际场景目录）与社区实现（`Dock-Bridge`、`StreamDockBridge`、官方默认场景包调查）：

```text
<name>.streamDockProfile            # ZIP 文件；解压后根目录即 manifest.json
├── manifest.json                   # 根场景清单
├── Images/                         # 扁平按键/图标图片（文件名一层）
│   └── <action>-<state>.png
└── profiles/
    └── <page-uuid>.sdProfile/
        ├── manifest.json           # 该页面
        └── Images/                 # 可选，通常共用根 Images/
```

根 `manifest.json`（本移植生成）：

```json
{
  "Actions": {},
  "DeviceModel": "20GBA9901",
  "DeviceSerialNumber": "",
  "DeviceUUID": "M18V25E",
  "Name": "PilotDeck M18",
  "Pages": {
    "Current": "<page1-uuid>.sdProfile",
    "Pages": ["<page1-uuid>.sdProfile", "<page2-uuid>.sdProfile", "..."]
  },
  "Version": "1.0"
}
```

页面 `manifest.json`（`profiles/<page-uuid>.sdProfile/manifest.json`）：

```json
{
  "Actions": {
    "0,0": {
      "ActionID": "<instance-uuid>",
      "Controller": "Keypad",
      "Name": "Trigger Action",
      "Settings": { "action_name": "v_lights", "sd_page": 0, "sd_profile": "PilotDeck M18", "...": "..." },
      "State": 0,
      "States": [{ "Image": "trigger-0.png", "ShowTitle": true, "TitleAlignment": "bottom" }],
      "UUID": "io.github.zaphireliu.pilotdeck.trigger"
    }
  },
  "DeviceModel": "20GBA9901",
  "DeviceUUID": "M18V25E",
  "Name": "",
  "Version": "1.0"
}
```

要点：

- 用户磁盘上的场景是一个目录（`%APPDATA%\HotSpot\StreamDock\profiles\<UUID>.sdProfile\`），其中根 `manifest.json` 可直接带第一页 `Actions`，其余页在 `profiles/<uuid>.sdProfile/`；而官方/第三方打包的 `.streamDockProfile` 归档更常见的是**根 manifest 的 `Actions` 为空**，全部页面作为 `profiles/<uuid>.sdProfile/` 子目录（本移植按后者生成，另保留兼容读取前者）。
- 动作实例的 `Settings` 原样传给插件；插件在 `willAppear` 等事件 payload 的 `settings` 里收到。本移植的自动切页依赖生成时写入的 `sd_page`（零基）与 `sd_profile`（`PilotDeck M18`）。
- `Pages.Pages` 顺序就是 `switchToProfile.page` 的 1-based 页序号；`Pages.Current` 是默认第一页。
- 归档需包含显式目录条目（`Images/`、`profiles/`、`profiles/<page>.sdProfile/`），文件名大小写使用 `.streamDockProfile` / `.sdProfile`（官方后缀表接受 `streamDockProfile`、`SDProfile`、`sdprofile` 等）。
- 内置场景安装流程：清单 `Profiles[].AutoInstall=true` 时，插件安装后应用会按 `DeviceType` 自动导入插件根目录 `<Name>` 指向的归档，并写入 `PreconfiguredName` / `InstalledByPluginUUID`。

## 5. 本移植实际使用的宿主事件子集

- **接收**：`willAppear`、`willDisappear`、`keyDown`、`keyUp`、`didReceiveSettings`、`didReceiveGlobalSettings`、`propertyInspectorDidAppear`、`propertyInspectorDidDisappear`、`sendToPlugin`、`deviceDidConnect`、`deviceDidDisconnect`、`applicationDidLaunch`、`applicationDidTerminate`、`systemDidWakeUp`、`dialRotate`、`dialDown`、`dialUp`、`touchTap`、`touchEvent`（`Knob`/`Encoder` 旋钮动作与 `Card`/触摸条；M18 不会触发后五类）。
- **发送**：`setImage`（base64 PNG）、`setState`、`setTitle`、`setSettings`（PI/插件）、`getGlobalSettings`/`setGlobalSettings`、`sendToPropertyInspector`、`showOk`、`showAlert`、`switchToProfile`、`logMessage`、`openUrl`。
- **未使用/不兼容**：`setFeedback`、`setFeedbackLayout`（已改用 `setImage` 绘制旋钮屏）；`didReceiveConfigurationContext`、`didInvokeMethod`（Stream Deck 8 AI，StreamDock 不发送）。

## 6. 安装、调试、打包

- 插件目录：`%APPDATA%\HotSpot\StreamDock\plugins\<uuid>.sdPlugin\`；新增/更新插件后需重启 StreamDock；运行中覆盖 exe 可能失败（先退出StreamDock）。
- 打包：把 `<uuid>.sdPlugin` 目录压成同名 ZIP（唯一顶层文件夹与文件名完全一致，不加 `.zip` 后缀，即 `io.github.zaphireliu.pilotdeck.sdPlugin`）；双击导入，或手动复制目录。
- 调试：CEF 调试地址在 `%APPDATA%\HotSpot\StreamDock\WebCache\DevToolsActivePort`（本轮为 23519，动态）；插件日志看 `%APPDATA%\HotSpot\StreamDock\logs\` 或调试窗口（`logMessage`）。
- 应用传给插件的 `application.version` 为 `3.10.188.226`（与安装包 `3.10.206.1103` 可能不同）。

## 7. 参考文件

- `mirabox-docs`（`sdk.key123.vip` 官方文档离线镜像）`docs/zh-cn/guide/{architecture,registration,manifest,events-received,events-sent,property-inspector,install,language-choice}.md`
- `StreamDockInfo` 子项目 `docs/REPORT_StreamDockInvestigation.md`（M18 硬件、注册信息、Profile 目录、HID）
- `StreamDockInfo` 子项目 `docs/data/plugin-registration-info.json`
- 社区格式参考：`feletoch/Dock-Bridge` `engine/read.py`/`engine/write.py`；`cmarabate/StreamDockBridge` `scripts/packageCleanProfile.js`
