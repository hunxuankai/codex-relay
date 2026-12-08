# 实施计划：连接档案与配置关联自动同步

## 检查点

状态：in_progress。用户已审阅并授权开发及后续发布。已完成档案摘要/创建/全局关联、共享值同步协调器、多个 CLI 引用、专用 Key 管理、前端关联/管理界面和动态 Profile 备份恢复入口。

验证记录：connection_workflow 最初缺少公开接口得到红色，逐步实现后三项通过；共享 Key 同步两个 Profile 与全局认证的服务专项通过；验证后失败恢复文件不存在状态以及环境 commit 后 marker 清理失败恢复两个变量/两个文件的协调专项通过。第一轮 core lib 241 通过/1 既有忽略（之后新增专项需再次覆盖）。前端受影响 5 文件共 26 项通过，类型检查通过。关联后的普通模型编辑/切换回归曾因旧校验器只读自有密钥失败，改用共享投影后通过。当前仍在补充安全、迁移、恢复和静态门禁，未声明子任务完成。

## 有序清单

前端组件边界：ConnectionsView 只编排 useConnections、创建表单、档案列表和既有两个条目管理对话框；ConnectionCreateForm 只持有短期创建草稿并发出 create；ConnectionBindingPanel 接收 target/kind，组合档案、地址和 Key 选择，显式保存绑定并发出 saved。useConnections 持有摘要/忙状态与请求序列，密钥管理继续使用独立短期 manager，不混入摘要状态。

1. 先锁定现有 v1/v2/v4 到共享档案的兼容映射与新 schema，给公开读取/保存接口增加红色测试。
2. 实现档案稳定 ID、摘要/管理 DTO、命名验证及引用占用规则。
3. 先验证跨文件与隔离注册表协调，再接入共享值全部引用自动同步和显式绑定。
4. 完成前端档案管理、关联、命名和短期密钥管理生命周期。
5. 补齐备份/恢复、自检、事件刷新、未知 TOML 保留和迁移回归，再更新相关规范与文案。

每个行为切片先以本 PRD 的公开边界得到红色测试，再最小实现并重构。编辑前加载 trellis-before-dev，验证按 trellis-check/父任务计划执行。核心实施和检查 inline。

## 验证范围

npm run test:rust:lib、test:rust:path-safety、test:rust:provider-workflow；受影响 Tauri 单测、core/主程序格式与 Clippy；档案/Provider/CLI 关联和 typed service/UI 专项、npm run typecheck。只写临时路径、假 Key 和随机隔离注册表子键。

命令与复用规则见[总实施计划](../12-08-connection-model-groups/implement.md)。记录真实执行命令、范围、退出码及输入版本；上述检查是未来实施计划，不是已经通过的证据。

## 收尾

完成后更新本文件检查点和父任务验收映射；相关规范/关于/README 纳入实际影响范围。精确提交和适用归档/日志由主会话执行，最终合并、清理和推送按父任务与用户规则统一收尾。

## 最终功能检查点

功能验收已完成，候选全量 `npm run check` 和普通构建均退出 0。详细范围、失败保留及产物哈希见 [发布验证记录](../12-08-connection-model-groups-release/validation.md)，对应父任务 [验收映射](../12-08-connection-model-groups/acceptance.md)。产品与规范进入候选提交；本轮收尾由主会话统一归档、记日志和推送。安装、真实推理及 Windows Authenticode 没有执行，不算通过。
