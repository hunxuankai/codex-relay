# 功能验收映射

最终代码门禁见 [发布验证记录](../12-08-connection-model-groups-release/validation.md)。以下为自动化及静态审查证据，不代表真实供应商推理或桌面人工升级。

| 验收 | 实现与验证边界 |
| --- | --- |
| AC1、AC8 | `connection_workflow` 与 `shared_key_save_updates_two_profiles_and_global_auth_without_changing_other_content`：独立条目绑定、全局及两 Profile 同步，其他配置保持原值 |
| AC2、AC3 | App、AboutView、CliProfilesView 回归；连接档案导航/术语与 README、产品契约同步；全局继续使用内置模型目录 |
| AC4、AC5 | `model_discovery`：仅选中 URL、逐 Key 请求、精确集合判等，失败和成功空列表不形成有效启动组 |
| AC6、AC7 | `group_preview_is_read_only_and_apply_creates_one_profile_with_safe_model_command` 与 ModelDiscoveryPanel：获取/预览不写、手选 Key/模型/名称后统一应用、复制不再次保存或执行 |
| AC9、AC10 | 旧格式只读投影、显式迁移备份、占用删除及漂移拒绝；外部同名 Profile 拒绝覆盖；未知 TOML 保留；v4 Astra ultra 只读映射 |
| AC11 | 取消/来源变更晚响应、失败 Key 重试、完成批次幂等取消、useModelGroups 旧 prepare 作废、重启历史和过期禁用复制 |
| AC12 | 分组 plan 预检和 `reuseExisting` 显式复用；组身份依模型集合，旧文件无自动删除/重命名操作；组应用及历史回归覆盖 |
| AC13 | model_http 的重定向、大小、结构、敏感和可执行 ID 拒绝；DTO/命令脱敏、路径哨兵与假 Key 边界；前端只传稳定 ID |
| AC14 | coordinated_tests 及两组部分失败：文件/变量完整恢复或明确失败；必要快照缺失写前拒绝；外部引用与系统变量提交前/后复核 |

规范已沉淀到 `project/connection-model-groups.md`，并更新事务、动态备份、环境凭据、架构和产品说明。远端发布结果由发布子任务单独验收。

发布子任务已完成：正式 Latest `v0.6.0`，候选 `40c7e6912d33d1e19158a4655995ba630b403181`；本地/远端完整门禁、普通构建、三项资产审计、独立 updater 公钥验签、公开及匿名下载核验均通过，历史 Release/tag 已清理。详细时间、哈希和未执行的安装/升级场景见 [发布证据](../12-08-connection-model-groups-release/release-evidence.md)。
