# Provider 删除引用及错误归属

## 背景
provider_service.rs:1092 把自身 global binding 也算作其他入口；ProvidersView.vue:142 失败仍关闭确认框，导致错误显示在右侧另一 Provider。

## 需求与验收
- R1 非活动 Provider 的同 ID 档案仅自身引用时可删除；原事务清理配置、私有条目、顺序和自身绑定，备份可恢复。
- R2 同 ID 档案有其他全局/CLI 引用时保留 CONNECTION_ENTRY_IN_USE，无写入或新备份。删除绑定到独立档案的 Provider 时保留档案。
- R3 删除失败保留目标确认框，框内显示本次安全错误，详情不重复显示。取消后不残留，新目标不展示旧错误，成功重试关闭，busy 防重。
- 当前活动 Provider 继续禁止直接删除。

## 行为边界
公开 Provider/Connection 服务使用 AppPaths::for_test；前端真实确认框搭配 composable mock。用户已明确要求实施，无阻塞问题。
