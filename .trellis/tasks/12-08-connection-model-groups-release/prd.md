# 完成验证并发布 Windows 更新

## 目标

用户已授权开发完成后发布更新：全量门禁、普通构建、版本说明、候选提交推送、Draft 资产审计、公开及在线核验。

## 需求

- 发布严格高于线上 Latest 的新版本，保持固定六文件版本和中文说明一致。
- 完成全量门禁、普通构建、候选提交推送和唯一远端工作流；完整审计 Draft 后按已获授权公开并在线核验。

## 验收标准

- [x] 实际检查/构建、候选 SHA、Run、Draft/公开审计均有记录，见 [validation.md](validation.md) 与 [release-evidence.md](release-evidence.md)。
- [x] 产物路径、大小、时间、SHA-256、签名关联与未执行的安装/升级场景准确报告。
- [x] 固定 Latest 清单指向新版本，历史清理结果已核验。

## 说明

- `prd.md` 只记录需求、约束和验收标准。
- 轻量任务可以只保留 PRD。
- 复杂任务在运行 `task.py start` 前还需添加记录技术设计的 `design.md`，以及记录实施计划的 `implement.md`。
