# 设计

用 global_bindings.iter 排除 key 为自身的绑定；所有 CLI 引用仍保护。保留同 ID 档案清理和原事务，去除重复 remove。不同 ID 档案不随 Provider 删除。

ProvidersView 协调目标、提交及本次错误；ConfirmDialog 展示可选 errorMessage；useProviders 保留共享 mutation 契约。依据本次错误对象身份屏蔽取消后的旧错误，允许后续新错误展示。成功按 mutation outcome 判断，失败保留目标，busy 防重。

不迁移数据，保留原备份回滚。
