# 技术设计

## 证据与假设
- ConnectionCreateForm.submit 在 emit 前清空 draft.apiKey，后端返回失败时没有保留草稿。
- connection_state::persist 遍历全部全局绑定并核对旧地址；未变化的 CLI 绑定也调用 binding_intact；写后再次校验全部 CLI 绑定。因此新增独立档案被旧配置漂移阻塞，刷新指纹不能解决语义漂移。
- 前次修复消除了缺失 TOML 路径的 panic，但保留了无关绑定阻塞创建的行为。本轮通过测试重新收窄同步范围。

## 后端方案
沿用 ConnectionService -> persist -> TransactionService，按绑定及解析后 URL/Key 的前后变化确定需要同步的引用。未变化且不是显式操作目标的引用不检查或改写运行配置/环境；实际变化引用及显式全局/CLI 目标继续原有完整校验，CLI 写后校验仅覆盖本次目标。内部 commit/persist 增加 global_target，避免同值全局绑定被视为无关操作。保持四文件指纹、动态备份、锁、原子写入和回滚。

## 前端组件边界
- ConnectionCreateForm：局部响应式草稿、验证、密码输入、create/cancel typed emits；提交失败保留草稿，组件 dispose 清除。
- ConnectionsView：保存编排；成功卸载表单，清理临时请求副本。
- useConnections：普通摘要、busy、指纹与刷新；不持有完整密钥。已通过红色回归确认排队刷新会抹掉失败提示；区分后台/手动刷新，后台刷新保留已有错误。
不引入新组件、存储版本、公共 DTO 或依赖。

## 兼容与回滚
调整前次过宽冲突回归，保留受影响写入的冲突保护。Git revert 可回滚本次改动；不操作真实配置、不构建发布安装包。
