<script setup lang="ts">
// Tool card: icon, name, description, favorite toggle. Whole card clickable.
import { computed } from "vue";
import { useRouter } from "vue-router";
import ToolIcon from "./ToolIcon.vue";
import { useI18n } from "@/i18n";
import type { ToolboxTool } from "../types/toolbox";

const props = defineProps<{
  tool: ToolboxTool;
  favorited: boolean;
}>();

const emit = defineEmits<{
  (e: "toggle-fav", id: string): void;
}>();

const { t } = useI18n();
const router = useRouter();

const name = computed(() => t(props.tool.nameKey));
const desc = computed(() => t(props.tool.descKey));

function open() {
  router.push(`/toolbox/${props.tool.id}`);
}

function onFavClick(e: MouseEvent) {
  e.stopPropagation();
  emit("toggle-fav", props.tool.id);
}
</script>

<template>
  <div class="tool-card" role="button" tabindex="0" @click="open" @keydown.enter="open" @keydown.space.prevent="open">
    <div class="tool-card__icon">
      <ToolIcon :name="props.tool.icon" :size="22" />
    </div>
    <div class="tool-card__body">
      <div class="tool-card__name" :title="name">{{ name }}</div>
      <div class="tool-card__desc" :title="desc">{{ desc }}</div>
    </div>
    <button
      class="tool-card__fav"
      :class="{ 'tool-card__fav--on': props.favorited }"
      :title="props.favorited ? t('tb.fav.remove') : t('tb.fav.add')"
      @click="onFavClick"
    >
      <svg width="16" height="16" viewBox="0 0 24 24" :fill="props.favorited ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
        <path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1.1 5.8-5.3-2.8-5.3 2.8 1.1-5.8L3.5 9.7l5.9-.8z" />
      </svg>
    </button>
  </div>
</template>

<style scoped>
.tool-card {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  padding: var(--space-4);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  cursor: pointer;
  transition: border-color 0.12s, background 0.12s;
  min-width: 0;
}
.tool-card:hover {
  border-color: var(--border-focus);
  background: var(--bg-hover);
}
.tool-card:focus-visible {
  outline: 1px solid var(--border-focus);
}
.tool-card__icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  flex-shrink: 0;
  border-radius: var(--radius-md);
  background: var(--bg-surface-2);
  border: 1px solid var(--border-default);
}
.tool-card__body {
  flex: 1;
  min-width: 0;
}
.tool-card__name {
  font-size: var(--font-size-base);
  font-weight: 600;
  color: var(--text-bright);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.tool-card__desc {
  margin-top: 2px;
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
  line-height: 1.4;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.tool-card__fav {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  background: transparent;
  border: none;
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  cursor: pointer;
  transition: color 0.12s, background 0.12s;
}
.tool-card__fav:hover {
  background: var(--bg-active);
  color: var(--warning);
}
.tool-card__fav--on {
  color: var(--warning);
}
</style>