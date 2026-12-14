# 打包验证记录

基于 main 的 125345076b8cf15b2d95b3e5ac0a51c67a0ac103，包含修复 6590ad3。未改动应用、依赖或打包配置。

使用成对 Relay 临时路径覆盖。Rust 开发环境预检通过，Cargo 并发为 2。按 NSIS 规范先执行 npm run check，再执行 npm run build。

- check start 2026-12-14T21:15:43.9217354+08:00
- check end 2026-12-14T21:20:04.2616984+08:00 exit=0 duration=260.3s
- build start 2026-12-14T21:20:04.3592233+08:00
- build end 2026-12-14T21:24:32.9766532+08:00 exit=0 duration=268.6s

Trellis 8 项、前端 442 项、发布控制台 107 项、Rust 564 项通过。Rust 按默认设置忽略 4 项，涉及两个显式临时 CLI 测试、控制台探测子进程入口和生产进程后端全量测试。前端构建提示部分压缩分块超过 500 kB。

## Windows x64 构建产物

- D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\CodexRelay.exe
  - 21987840 字节，写入时间 2026-12-14T13:24:32.9090767Z，文件与产品版本 0.7.0 / 0.7.0，签名状态 NotSigned
  - SHA-256 CC645B804254BD9B25E349337DF752ABD32B1BBD541A95DC572C11EC94357A90
- D:\Kai\Project\unifyProject\codex-relay\src-tauri\target\release\bundle\nsis\Codex Relay_0.7.0_x64-setup.exe
  - 5211511 字节，写入时间 2026-12-14T13:24:32.7220072Z，文件与产品版本 0.7.0 / 0.7.0，签名状态 NotSigned
  - SHA-256 D817F415FAFF94A97ED3C99071B18111CD2AD21D8C9BDE0F5FE4BBC7DF804FD3

本地日志和清单保存在 Git 忽略目录 artifacts/package-1253450/。清单已根据系统临时目录和各文件实际版本校正，复核了字节数和 SHA-256。旧版本安装器未计入本轮产物。未运行安装器，未验证安装、升级或卸载，未公开发布。
