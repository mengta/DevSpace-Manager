<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { describeError, type AppError } from "@/types/error";
import { useI18n } from "@/i18n";
import { useEvents } from "@/composables/useEvents";
import { useToast } from "@/composables/useToast";
import ToastContainer from "@/components/ToastContainer.vue";
import ToolboxPalette from "@/modules/developer-toolbox/components/ToolboxPalette.vue";
import { useToolPalette } from "@/modules/developer-toolbox/composables/useToolPalette";

const { t } = useI18n();
const events = useEvents();
const toast = useToast();
const router = useRouter();
const bootError = ref<string | null>(null);
const { openPalette } = useToolPalette();

// Global Ctrl+K: tool palette (works from any page; selecting a tool jumps to /toolbox).
function onPaletteHotkey(e: KeyboardEvent): void {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    openPalette();
  }
}

const navGroups = computed(() => [
  {
    label: t("nav.group_space"),
    items: [
      { path: "/dashboard", label: t("nav.dashboard"), icon: "▤" },
      { path: "/scan", label: t("nav.scan"), icon: "🔍" },
      { path: "/environments", label: t("nav.environments"), icon: "⚙" },
      { path: "/tasks", label: t("nav.tasks"), icon: "☰" },
    ],
  },
  {
    label: t("nav.group_toolbox"),
    items: [{ path: "/toolbox", label: t("nav.toolbox"), icon: "⚒" }],
  },
  {
    label: t("nav.group_misc"),
    items: [{ path: "/settings", label: t("nav.settings"), icon: "✦" }],
  },
]);

onMounted(() => {
  window.addEventListener("keydown", onPaletteHotkey);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onPaletteHotkey);
});

onMounted(async () => {
  // Global disk-threshold alerts (fired by the background monitor).
  try {
    await events.start({
      onDiskThreshold: (p: { drive: string; free_percent: number }) => {
        toast.warning(t("dash.threshold_alert", { drive: p.drive, pct: p.free_percent }));
      },
    });
  } catch {
    /* alert subscription is best-effort */
  }
  try {
    const firstRun = await invoke<boolean>("onboarding_check");
    if (firstRun) {
      await router.replace("/onboarding");
    }
  } catch (e) {
    bootError.value = describeError(e as AppError);
  }
});
</script>

<template>
  <div class="app-shell">
    <nav class="sidebar">
      <div class="brand">
        <span class="brand-mark">DS</span>
        <span class="brand-name">DevSpace Manager</span>
      </div>
      <ul class="nav-list">
        <li v-for="group in navGroups" :key="group.label" class="nav-group">
          <div class="nav-group__label">{{ group.label }}</div>
          <ul class="nav-group__items">
            <li v-for="item in group.items" :key="item.path">
              <router-link :to="item.path" class="nav-link" active-class="nav-link--active">
                <span class="nav-icon">{{ item.icon }}</span>
                <span class="nav-label">{{ item.label }}</span>
              </router-link>
            </li>
          </ul>
        </li>
      </ul>
      <div class="sidebar-footer">
        <span class="version">v0.1.0 · MIT</span>
      </div>
    </nav>
    <main class="content">
      <div v-if="bootError" class="boot-error">{{ bootError }}</div>
      <router-view />
    </main>
    <ToastContainer />
    <ToolboxPalette />
  </div>
</template>

<style scoped>
.app-shell {
  display: flex;
  height: 100vh;
  width: 100vw;
}
.sidebar {
  width: 220px;
  flex-shrink: 0;
  background: var(--bg-surface);
  border-right: 1px solid var(--border-default);
  display: flex;
  flex-direction: column;
}
.brand {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-4);
  border-bottom: 1px solid var(--border-default);
}
.brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: var(--radius-md);
  background: var(--accent);
  color: var(--text-bright);
  font-weight: 700;
  font-size: var(--font-size-sm);
}
.brand-name {
  font-size: var(--font-size-lg);
  font-weight: 600;
  color: var(--text-bright);
}
.nav-list {
  list-style: none;
  margin: 0;
  padding: var(--space-2);
  flex: 1;
  overflow-y: auto;
}
.nav-group {
  margin-bottom: var(--space-3);
}
.nav-group__label {
  padding: var(--space-1) var(--space-3);
  font-size: var(--font-size-xs);
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.nav-group__items {
  list-style: none;
  margin: 0;
  padding: 0;
}
.nav-link {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  text-decoration: none;
  transition: background 0.12s, color 0.12s;
}
.nav-link:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.nav-link--active {
  background: var(--bg-active);
  color: var(--text-bright);
}
.nav-icon {
  width: 18px;
  text-align: center;
  font-size: var(--font-size-base);
}
.nav-label {
  font-size: var(--font-size-base);
}
.sidebar-footer {
  padding: var(--space-3);
  border-top: 1px solid var(--border-default);
}
.version {
  font-size: var(--font-size-xs);
  color: var(--text-muted);
}
.content {
  flex: 1;
  overflow-y: auto;
  background: var(--bg-base);
  padding: var(--space-5);
}
.boot-error {
  background: rgba(244, 135, 113, 0.12);
  border: 1px solid var(--danger);
  color: var(--danger);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  margin-bottom: var(--space-4);
}
</style>