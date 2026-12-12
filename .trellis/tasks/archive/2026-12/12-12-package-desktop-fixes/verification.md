# 打包记录

- 源码基线：2ea81a95ddb097e85ae3d8937698e529d87170d7；版本 0.7.0。
- 工具链：rustc 1.97.1、Clippy 0.1.97。
- 环境：main 干净，无 Tauri Rust watcher；D 盘可用约 135 GiB。运行中的 CodexRelay 位于已安装目录，不是 workspace 构建目标。
- 验证范围：这是面向用户的 Windows 安装包，按 NSIS 发布契约运行 npm run check，随后 npm run build；本地生成与发布/安装分开记录。
- 阶段：环境、全量检查、Release/NSIS 构建与产物核对已完成，进入 Git 记录/归档/推送收尾。

## 全量检查

`npm run check` 退出 0：Trellis 8 项、前端主入口 404 项、发布控制台前端入口 107 项、workspace Rust 报告 532 项通过，失败 0；两套类型检查、依赖图、fmt 与 workspace Clippy 均通过。

Rust 默认忽略 4 项：自检原生窗口夹具由父测试显式启动并执行；2 项真实 CLI 契约需要专用可执行文件/哈希而默认不触碰用户安装；1 项通过生产发布后端递归运行全项目检查的慢测试默认忽略。本次遵循普通 check 入口，不额外启动上述可选真实 CLI。

日志保存在忽略目录 `artifacts/package-desktop-fixes-20261212/check.log`。前端主入口和发布控制台入口有既有重复覆盖，不把 404+107 描述为独立用例去重数。

## 普通构建

2026-12-12 16:06:31（Asia/Shanghai）开始 `npm run build`，退出 0；Tauri 报告 optimized 编译 3 分 16 秒，生成一个 NSIS bundle。VueUse 注释位置及 500 kB chunk 体积警告保留，没有因此修改依赖、超时或拆包配置。构建日志位于 `artifacts/package-desktop-fixes-20261212/build.log`；精确开始时间另存 `build-started.txt`。

## 实际产物

以下文件均于 2026-12-12 16:10:22（Asia/Shanghai）写入，晚于本轮构建开始；PE FileVersion/ProductVersion 均为 0.7.0，Get-AuthenticodeSignature 均返回 NotSigned。

| 绝对路径 | 字节 | SHA-256 |
| --- | --- | --- |
| D:/Kai/Project/unifyProject/codex-relay/src-tauri/target/release/CodexRelay.exe | 21360128 | 05f02f12742c2fc66fbc01b4d001c459d02ae5924e14554d025b6627069d591f |
| D:/Kai/Project/unifyProject/codex-relay/src-tauri/target/release/bundle/nsis/Codex Relay_0.7.0_x64-setup.exe | 5094314 | ff9311e5238f486f757c8262a338ea1e78256135fd7040e2350e0c5bab8a7f4c |
| D:/Kai/Project/unifyProject/codex-relay/artifacts/package-desktop-fixes-20261212/CodexRelay_0.7.0_x64-setup.exe | 5094314 | ff9311e5238f486f757c8262a338ea1e78256135fd7040e2350e0c5bab8a7f4c |

交付副本与原 NSIS 的 SHA-256 已相等核验。原始机器清单为 `artifacts/package-desktop-fixes-20261212/artifacts.json`，同目录 `SHA256SUMS.txt` 提供安装包校验值；这些产物及日志均在 Git 忽略目录。

## 验证边界与规范判断

- 本次仅打包，不修改运行时代码、版本、依赖、安装器或发布配置；已完成必要全量门禁，无需新增测试或修改规范。
- 未运行安装器，未验证本轮安装、升级、UAC、原生窗口鼠标拖拽或托盘行为；不访问真实用户配置，也不退出已安装应用。
- 未发布 GitHub Release/Tag，未生成 updater .sig/latest.json；NotSigned 不得描述为 Windows 已签名发布者。
- 基线包含修复提交 19e21e7；本轮 Git 只提交任务与会话记录，构建源码仍对应 2ea81a9 的运行时代码。
