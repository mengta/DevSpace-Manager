<script setup lang="ts">
import { ref, onMounted } from "vue";
import { useRouter } from "vue-router";
import Button from "@/components/Button.vue";
import Card from "@/components/Card.vue";
import AlertBar from "@/components/AlertBar.vue";
import Badge from "@/components/Badge.vue";
import { useSystemStore } from "@/stores/system";
import { useOnboarding } from "@/composables/useOnboarding";
import { useToast } from "@/composables/useToast";
import { formatBytes } from "@/utils/format";
import type { MigrationSuggestion } from "@/types";

const router = useRouter();
const systemStore = useSystemStore();
const onboarding = useOnboarding();
const toast = useToast();

const step = ref(0);
const completing = ref(false);
const suggestions = ref<MigrationSuggestion[]>([]);
const selectedDrive = ref<string>("");

onMounted(async () => {
  await systemStore.init();
  const nonSystem = systemStore.disks.find((d) => !d.is_system && !d.unavailable);
  if (nonSystem) selectedDrive.value = nonSystem.drive_letter;
  try {
    suggestions.value = await onboarding.suggestions();
  } catch {
    /* ignore */
  }
});

async function complete() {
  completing.value = true;
  try {
    await onboarding.complete();
    toast.success("初始化完成，欢迎使用 DevSpace Manager");
    await router.replace("/dashboard");
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    completing.value = false;
  }
}

async function restartAsAdmin() {
  try {
    await systemStore.restartAsAdmin();
  } catch (e) {
    toast.error((e as Error).message);
  }
}

</script>

<template>
  <div class="onboarding">
    <div class="onboarding__steps">
      <span v-for="(_, i) in 4" :key="i" class="step-dot" :class="{ active: i === step, done: i < step }" />
    </div>

    <Card elevation title="欢迎使用 DevSpace Manager" subtitle="开发环境空间管理工具 · 开源免费">
      <!-- Step 0: Welcome -->
      <div v-if="step === 0" class="step">
        <p class="step__intro">
          DevSpace Manager 帮助你将 Docker、Maven、Gradle、Node.js、npm、pnpm、Python、Rust、WSL
          等开发环境的缓存和依赖目录迁移到其他磁盘，释放系统盘空间，同时保证开发工具正常工作。
        </p>
        <ul class="feature-list">
          <li>✓ 迁移可追踪、可验证、可回滚</li>
          <li>✓ 不主动删除源文件，安全优先</li>
          <li>✓ 支持官方配置、Junction、符号链接多种迁移策略</li>
          <li>✓ 自动化规则与磁盘阈值告警</li>
        </ul>
        <div class="step__actions">
          <Button variant="primary" @click="step = 1">下一步</Button>
        </div>
      </div>

      <!-- Step 1: Admin check -->
      <div v-else-if="step === 1" class="step">
        <AlertBar
          v-if="systemStore.admin && !systemStore.admin.is_admin"
          tone="warning"
          title="未以管理员身份运行"
          dismissible
        >
          创建符号链接需要管理员权限。建议以管理员身份重启应用。
        </AlertBar>
        <AlertBar v-else tone="success" title="权限检查通过">
          当前已具备管理员权限，所有迁移策略均可使用。
        </AlertBar>
        <div class="step__actions">
          <Button variant="ghost" @click="step = 0">上一步</Button>
          <Button
            v-if="systemStore.admin && !systemStore.admin.is_admin"
            variant="secondary"
            @click="restartAsAdmin"
          >
            以管理员重启
          </Button>
          <Button variant="primary" @click="step = 2">下一步</Button>
        </div>
      </div>

      <!-- Step 2: Disk selection -->
      <div v-else-if="step === 2" class="step">
        <p class="step__hint">选择默认迁移目标磁盘（非系统盘推荐）：</p>
        <div class="disk-grid">
          <label
            v-for="d in systemStore.disks.filter((x) => !x.unavailable)"
            :key="d.drive_letter"
            class="disk-option"
            :class="{ selected: selectedDrive === d.drive_letter }"
          >
            <input v-model="selectedDrive" type="radio" :value="d.drive_letter" class="sr-only" />
            <div class="disk-option__head">
              <span class="disk-option__letter">{{ d.drive_letter }}</span>
              <Badge v-if="d.is_system" tone="warning" label="系统盘" />
            </div>
            <div class="disk-option__info">
              <span>可用 {{ formatBytes(d.free_bytes) }}</span>
              <span>共 {{ formatBytes(d.total_bytes) }}</span>
            </div>
          </label>
        </div>
        <div class="step__actions">
          <Button variant="ghost" @click="step = 1">上一步</Button>
          <Button variant="primary" :disabled="!selectedDrive" @click="step = 3">下一步</Button>
        </div>
      </div>

      <!-- Step 3: Suggestions + complete -->
      <div v-else class="step">
        <p class="step__hint">以下目录建议迁移以释放系统盘空间：</p>
        <div v-if="suggestions.length > 0" class="suggestion-list">
          <div v-for="s in suggestions" :key="s.directory_id" class="suggestion-item">
            <span class="suggestion-item__tool">{{ s.tool }}</span>
            <span class="suggestion-item__path" :title="s.source_path">{{ s.source_path }}</span>
            <Badge tone="info" :label="formatBytes(s.size_bytes)" />
            <span class="suggestion-item__target">→ {{ s.target_drive }}</span>
          </div>
        </div>
        <AlertBar v-else tone="info">暂无迁移建议，你可以在扫描完成后手动迁移。</AlertBar>
        <div class="step__actions">
          <Button variant="ghost" @click="step = 2">上一步</Button>
          <Button variant="primary" :loading="completing" @click="complete">完成初始化</Button>
        </div>
      </div>
    </Card>
  </div>
</template>

<style scoped>
.onboarding {
  max-width: 640px;
  margin: var(--space-6) auto;
}
.onboarding__steps {
  display: flex;
  justify-content: center;
  gap: var(--space-2);
  margin-bottom: var(--space-4);
}
.step-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--bg-surface-2);
}
.step-dot.active {
  background: var(--accent);
}
.step-dot.done {
  background: var(--success);
}
.step__intro {
  color: var(--text-primary);
  line-height: 1.7;
  margin: 0 0 var(--space-4);
}
.feature-list {
  list-style: none;
  padding: 0;
  margin: 0 0 var(--space-4);
  color: var(--text-secondary);
}
.feature-list li {
  padding: var(--space-1) 0;
}
.step__hint {
  color: var(--text-secondary);
  margin: 0 0 var(--space-3);
}
.step__actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
  margin-top: var(--space-5);
}
.disk-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
  gap: var(--space-3);
}
.disk-option {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  cursor: pointer;
  transition: border-color 0.12s, background 0.12s;
}
.disk-option:hover {
  background: var(--bg-hover);
}
.disk-option.selected {
  border-color: var(--accent);
  background: rgba(0, 122, 204, 0.1);
}
.disk-option__head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.disk-option__letter {
  font-size: var(--font-size-xl);
  font-weight: 700;
  color: var(--text-bright);
}
.disk-option__info {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
}
.suggestion-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  max-height: 280px;
  overflow-y: auto;
}
.suggestion-item {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  background: var(--bg-surface-2);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-sm);
}
.suggestion-item__tool {
  font-weight: 600;
  color: var(--text-bright);
  min-width: 70px;
}
.suggestion-item__path {
  flex: 1;
  color: var(--text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
}
.suggestion-item__target {
  color: var(--accent-hover);
}
</style>