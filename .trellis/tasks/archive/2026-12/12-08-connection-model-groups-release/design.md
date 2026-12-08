# 发布设计

用户已明确授权开发完成后发布更新。依赖全部功能和验证完成，发布源为已配置远端 main，目标版本严格高于线上 Latest。

本地门禁在成对 Relay 安全覆盖下执行，不使用会丢弃覆盖的控制台完整本地管线。远端复用生产 SystemGhBackend、DraftAuditService、GithubReleaseService，不读取私钥或手动推送 Tag。只派发唯一候选 Run，完整审计 Draft 后按已获授权公开同一 Release，再核验 Latest、manifest、资产与历史清理。

密码学验签、Windows Authenticode、安装、UAC、Sandbox 与应用内更新分别记录，未执行不声明成功。
