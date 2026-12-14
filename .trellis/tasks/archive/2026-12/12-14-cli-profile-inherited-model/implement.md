# 实施与验证记录

## 当前进度

2026-12-14 完成 AC1 至 AC4 的实现与验证。此前两个隔离用例证明了旧行为，临时用例已清理。

- 手动校验已完成。执行 `npm test -- src/components/connections/CliProfileModelDialog.test.ts -t 允许添加继承的同名模型`，旧逻辑未发出 `add`（退出 1）。限定仅与独立模型比对后，继承同名、格式、手动重复和独立模型对照通过（1 项，退出 0）。
- 候选可见性已完成。执行 `npm test -- src/views/CliProfilesView.test.ts -t 已获取的继承模型`，旧逻辑隐藏了同名应用按钮（退出 1）。按独立来源过滤后，获取项、手动另存、复制和共享候选的分开显示通过（1 项，退出 0）。
- 同名刷新时，移除来源监听后，复制提示未清除，回归测试失败。弹窗现监听 Profile 单独指定的模型。来源从 `default` 切换为 `profile` 时，即使 ID 不变，也会清除对应的选择、预览和复制反馈。候选重新出现时保持未选中。
- 模型继承与等级继承的标签有相同的文字片段。单独检查模型行后，手动添加和直接使用获取项两个用例均发现旧标签在来源刷新后仍停留在 DOM（36 项通过，2 项失败）。沿用卡片的 `disable-transitions` 后，两项均通过。
- 更新 README、关于页面和两份项目规范。沿用已有的候选保存和模型应用事务，未改动生产后端、IPC 或数据格式。

## 验收证据

- AC1、AC2 覆盖空列表添加、重复手动项拦截、获取项另存与合并、复制命令和共享候选。添加与复制均未触发模型应用。
- AC3、AC4 覆盖使用最新指纹应用、失败重试、同名应用后卡片和弹窗的模型及等级标记、不同 Profile 独立过滤、独立等级保留。前端测试模拟 Tauri 与剪贴板边界。
- Rust 测试在临时目录中为两个 Profile 仅写入 `model_provider`。保存候选后原文件不变，应用后仅目标 Profile 增加 `model`，全局文件和另一个 Profile 字节不变。随后模拟全局模型和等级变更，目标模型保持固定，等级从 `max` 跟随至 `high`。

## 最终检查

风险集中于前端候选校验、列表过滤和来源刷新，按局部功能范围验证。前端与 Rust 检查使用成对临时路径覆盖，未读取或修改真实用户配置。以下检查均退出 0。

| 命令 | 结果 |
| --- | --- |
| `npm test -- src/components/connections/CliProfileModelDialog.test.ts src/views/CliProfilesView.test.ts src/views/AboutView.test.ts` | 3 个文件，38 项通过 |
| `npm run typecheck` | 通过 |
| `npm run test:rust:lib -- apply_cli_profile_model` | 4 项通过 |
| `cargo fmt --all --check --manifest-path src-tauri/Cargo.toml` | 通过 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target -p codex-relay-core --all-targets --all-features -- -D warnings` | 通过 |
| `npm run test:trellis` | 8 项通过 |
| `python .trellis/scripts/task.py validate .trellis/tasks/12-14-cli-profile-inherited-model` | 通过，跳过不存在的两份可选 JSONL 文件 |
| `git diff --check` | 无空白错误，Git 提示部分文件换行符将转换为 CRLF |

未执行全仓检查、Windows 安装包构建、安装或真实用户环境手工验证。
