<script setup lang="ts">
import { onBeforeUnmount, shallowRef } from 'vue'
import { ElButton, ElCard } from 'element-plus'
import appIcon from '../assets/app-icon.svg'

const props = defineProps<{
  appVersion: string | null
  configDirectory: string | null
}>()

defineEmits<{
  openDirectory: []
}>()

const copiedPath = shallowRef(false)
let copyTimer: ReturnType<typeof setTimeout> | null = null

async function copyConfigPath() {
  if (!props.configDirectory) return
  try {
    await navigator.clipboard.writeText(props.configDirectory)
    copiedPath.value = true
    if (copyTimer) clearTimeout(copyTimer)
    copyTimer = setTimeout(() => {
      copiedPath.value = false
    }, 2000)
  } catch {
    copiedPath.value = false
  }
}

onBeforeUnmount(() => {
  if (copyTimer) clearTimeout(copyTimer)
})
</script>

<template>
  <main class="about-view" aria-label="关于 Codex Relay">
    <header class="view-header">
      <img class="about-logo" :src="appIcon" alt="" />
      <div class="header-copy">
        <h1>关于 Codex Relay</h1>
        <p class="summary">
          Codex Relay 是面向 Windows 10/11 的本机 Provider 配置管理工具，通过受保护的文件事务为每个
          Provider 独立切换多个命名 Base URL 与多个命名 API Key，并按个人习惯持久化 Provider 列表顺序；
          连接档案集中管理多地址和 Key，供全局配置与 CLI Profiles 关联。
        </p>
      </div>
    </header>

    <ElCard class="info-card current-info" shadow="never" aria-labelledby="current-info-title">
      <div class="card-head-row">
        <h2 id="current-info-title">运行环境与路径</h2>
        <div class="info-actions">
          <ElButton
            v-if="configDirectory"
            size="small"
            native-type="button"
            aria-label="复制当前 Codex 配置目录"
            @click="copyConfigPath"
          >
            {{ copiedPath ? '已复制路径' : '复制路径' }}
          </ElButton>
          <ElButton
            type="primary"
            plain
            size="small"
            native-type="button"
            aria-label="打开当前 Codex 配置目录"
            @click="$emit('openDirectory')"
          >
            打开配置目录
          </ElButton>
        </div>
      </div>
      <dl class="info-list">
        <div>
          <dt>软件版本</dt>
          <dd class="mono">当前版本：{{ appVersion ?? '暂不可用' }}</dd>
        </div>
        <div>
          <dt>Codex 配置目录</dt>
          <dd><code class="mono">{{ configDirectory ?? '正在检测' }}</code></dd>
        </div>
      </dl>
    </ElCard>

    <ElCard class="info-card" shadow="never" aria-labelledby="architecture-map-title">
      <h2 id="architecture-map-title">连接档案、全局配置与 CLI Profiles 的关系</h2>
      <div class="concept-grid">
        <article class="concept-tile">
          <h3>连接档案（共享源）</h3>
          <p>集中维护多个命名 Base URL 与多个命名 API Key。保存档案中地址或 Key 的新值，会同步所有明确引用；各入口选择相互独立。</p>
        </article>
        <article class="concept-tile">
          <h3>全局配置（默认 Codex）</h3>
          <p>管理 <code>config.toml</code> 与 <code>auth.json</code> 的默认 Provider，全局配置继续使用内置模型目录与每个 Provider 的 Fast 偏好。</p>
        </article>
        <article class="concept-tile">
          <h3>CLI Profiles（独立入口）</h3>
          <p>识别 <code>env_key</code> 与 <code>experimental_bearer_token</code>，展示 Profile 自身或继承的默认模型。保留原生 <code>codex -p</code> 命令，每个 Profile 独立运行，不切换全局配置；也可从模型候选复制本次启动用的 <code>-m</code> 覆盖，不修改默认配置。</p>
        </article>
      </div>
    </ElCard>

    <div class="two-col-cards">
      <ElCard class="info-card" shadow="never" aria-labelledby="workflow-title">
        <h2 id="workflow-title">工作原理与 Fast 服务层</h2>
        <ol class="detail-list">
          <li><code>config.toml</code> 保存每个 Provider 的官方定义（<code>model_providers</code>）和当前实际 <code>base_url</code>，以及顶层 <code>model_provider</code>、<code>model</code>、<code>model_reasoning_effort</code> 与 <code>cli_auth_credentials_store</code>。</li>
          <li><code>provider-preferences.json</code> 保存连接档案地址、配置关联、CLI 候选模型、列表顺序与每个 Provider 的 Fast 偏好；旧版模型组快照仅为兼容保留，不再展示或应用。</li>
          <li><code>providers.json</code> 保存命名 API Key 与档案 Key；Base URL 与 API Key 可以独立切换。</li>
          <li>切换 Provider 时，将其预选地址、密钥、模型、推理强度和 Fast 偏好同步到 <code>config.toml</code> 与 <code>auth.json</code>；每次写入前自动创建事务备份。</li>
          <li>Fast 开启后写入 <code>service_tier = "fast"</code> 并单向确保 <code>features.fast_mode = true</code>；关闭 Fast 只移除 service_tier。当前模型不支持 Fast 时保持关闭；Fast 可能产生额外费用。</li>
        </ol>
      </ElCard>

      <ElCard class="info-card" shadow="never" aria-labelledby="availability-title">
        <h2 id="availability-title">CLI Profiles 与可用性测试</h2>
        <ul class="detail-list">
          <li><strong>CLI 认证与生效</strong>：新建默认配置内 Token，也可选 Windows 用户环境变量；关联连接档案后由档案同步。Token 修改后可在原终端重新启动 Codex，环境变量需刷新终端；已运行的 Codex 不会热更新。</li>
          <li><strong>关联核对</strong>：连接档案区分正常关联、目标已不存在、配置已变化和暂无法核验。刷新只读取状态；缺失记录可单独清理，变化的配置可在核对差异后重新关联，操作前自动备份。</li>
          <li><strong>按需联网</strong>：只有用户显式启动 API/Codex 测试，或点击已关联 Profile 的“获取模型列表”时才访问 Provider 模型网络；启动、列表刷新和打开页面不会自动获取。</li>
          <li><strong>模型候选</strong>：Profile 显示自身默认模型或继承的全局默认模型。相同连接地址和 Key 的入口共享候选，未关联入口仅手动维护。继承模型可另存为候选或应用到当前 Profile。复制候选命令只提供单次运行覆盖。</li>
          <li><strong>命令覆盖</strong>：原命令保持 <code>codex -p &lt;name&gt;</code>；选择候选后可复制 <code>codex -p &lt;name&gt; -m &lt;model&gt;</code>。复制不会启动 Codex 或修改 Profile，Key 不会进入剪贴板。</li>
          <li><strong>API 可用性测试</strong>：发送一次无工具、非流式、最多 16 个输出 token 的最小 Responses 请求；点击 API 测试后详情弹窗立即打开，请求和响应区域在测试过程中分别显示 loading，支持 Escape、点击遮罩或关闭按钮关闭；不显示 Header、API Key 或代理地址。</li>
          <li><strong>Codex 兼容性测试</strong>：不按固定版本号限制，显示检测版本与结束阶段，在隔离环境中发送一次正常 Codex 回合；不会修改当前 config.toml 或 auth.json。测试结果只保存在本次会话内。</li>
        </ul>
      </ElCard>
    </div>

    <ElCard class="info-card" shadow="never" aria-labelledby="modified-title">
      <h2 id="modified-title">受管文件与系统影响范围</h2>
      <div class="content-grid">
        <article class="content-section">
          <h3>Codex 配置目录</h3>
          <ul>
            <li><code>config.toml</code>：局部修改 <code>model_providers</code> 与顶层投影，保留注释、未知字段与其他配置。</li>
            <li><code>auth.json</code>：只保存当前生效的 <code>OPENAI_API_KEY</code>。</li>
            <li><code>&lt;名称&gt;.config.toml</code>：CLI Profile 显式创建、关联或编辑认证时更新。</li>
          </ul>
        </article>
        <article class="content-section">
          <h3>Codex Relay 应用数据</h3>
          <ul>
            <li><code>providers.json</code>、<code>provider-preferences.json</code>、<code>settings.json</code> 与 <code>transaction.json</code>。</li>
            <li><code>backups/</code>：事务快照与元数据，备份页支持使用 Windows 记事本打开所选文件。</li>
            <li><code>logs/</code>：经过脱敏的滚动日志。</li>
          </ul>
        </article>
        <article class="content-section">
          <h3>Windows 系统与更新</h3>
          <ul>
            <li>仅切换“开机启动”时修改当前用户级自启状态。</li>
            <li>应用会在启动时及运行期间每小时自动检查一次更新，但不会自动下载或安装。</li>
            <li>已安装版本升级会沿用原安装目录；如需更换目录请先卸载旧版再重装。</li>
          </ul>
        </article>
      </div>
    </ElCard>

    <ElCard class="info-card warning-card" shadow="never" aria-labelledby="security-title">
      <h2 id="security-title">数据与安全提示</h2>
      <ul class="detail-list">
        <li><code>providers.json</code>、<code>auth.json</code>、配置内 Token 的 Profile TOML 和配置备份可能包含明文 API Key。</li>
        <li>API Key 只在显式打开“管理与查看”对话框时加载到前端，打开管理器后默认明文显示，关闭即清空。</li>
        <li>删除或替换本机密钥不会在供应商平台吊销凭据；怀疑泄漏时请立即前往平台轮换。</li>
        <li>卸载程序不会删除 Codex 配置、应用数据、API Key、日志或备份，也不会删除 CLI Profiles 使用的用户环境变量。</li>
      </ul>
    </ElCard>
  </main>
</template>

<style scoped>
.about-view,
.content-grid,
.content-section,
.two-col-cards,
.concept-grid,
.info-list,
.detail-list {
  display: grid;
  grid-auto-rows: max-content;
  gap: 0.75rem;
}

.about-view {
  padding: 1rem 1.25rem;
  min-width: 0;
}

.view-header {
  display: flex;
  align-items: center;
  gap: 0.8rem;
}

.about-logo {
  width: 38px;
  height: 38px;
  border-radius: 9px;
  flex-shrink: 0;
}

.header-copy {
  display: grid;
  gap: 0.15rem;
  min-width: 0;
}

.view-header h1,
.summary,
.info-card h2,
.content-section h3,
.concept-tile h3,
.concept-tile p,
.info-list,
.info-list dd {
  margin: 0;
}

.view-header h1 {
  font-size: 1.2rem;
  font-weight: 700;
}

.summary {
  color: var(--text-secondary);
  font-size: 0.84rem;
  line-height: 1.55;
}

.info-card :deep(.el-card__body) {
  display: grid;
  gap: 0.7rem;
  padding: 0.85rem 0.95rem;
}

.info-card h2 {
  font-size: 0.95rem;
  font-weight: 650;
}

.card-head-row,
.info-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.45rem;
}

.card-head-row {
  justify-content: space-between;
}

.info-list div {
  display: grid;
  grid-template-columns: 8.5rem minmax(0, 1fr);
  gap: 0.6rem;
  font-size: 0.84rem;
}

.info-list dt {
  color: var(--text-tertiary);
  font-weight: 600;
}

.concept-grid {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}

.concept-tile,
.content-section {
  align-content: start;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  padding: 0.7rem 0.8rem;
  background: var(--surface-muted);
}

.concept-tile {
  display: grid;
  gap: 0.3rem;
}

.concept-tile h3,
.content-section h3 {
  font-size: 0.86rem;
  font-weight: 650;
}

.concept-tile p,
.detail-list li,
.content-section li {
  font-size: 0.82rem;
  color: var(--text-secondary);
  line-height: 1.55;
}

.two-col-cards {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.content-grid {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}

.detail-list,
.content-section ul {
  margin: 0;
  padding-left: 1.15rem;
}

.warning-card {
  border-color: var(--warning-border);
  background: var(--warning-soft);
}

code {
  overflow-wrap: anywhere;
}

@media (max-width: 780px) {
  .concept-grid,
  .two-col-cards,
  .content-grid {
    grid-template-columns: 1fr;
  }

  .info-list div {
    grid-template-columns: 1fr;
    gap: 0.2rem;
  }
}
</style>
