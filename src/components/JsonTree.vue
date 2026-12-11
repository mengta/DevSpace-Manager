<script setup lang="ts">
import { computed, ref } from "vue";

// Recursive JSON tree, VS Code style: collapsible branches, colored scalars.
const props = withDefaults(
  defineProps<{
    label?: string;
    value: unknown;
    depth?: number;
  }>(),
  { label: "", depth: 0 }
);

const isBranch = computed(
  () => props.value !== null && typeof props.value === "object"
);
const collapsed = ref(props.depth >= 3);

const entries = computed(() => {
  if (!isBranch.value) return [] as { key: string; val: unknown }[];
  const v = props.value as Record<string, unknown> | unknown[];
  return Array.isArray(v)
    ? v.map((val, i) => ({ key: String(i), val }))
    : Object.entries(v as Record<string, unknown>).map(([k, val]) => ({
        key: k,
        val,
      }));
});

const typeLabel = computed(() =>
  Array.isArray(props.value)
    ? `[${entries.value.length}]`
    : `{${entries.value.length}}`
);

function toggle() {
  collapsed.value = !collapsed.value;
}

function scalarClass(v: unknown): string {
  if (typeof v === "string") return "json-str";
  if (typeof v === "number" || typeof v === "boolean") return "json-num";
  if (v === null) return "json-null";
  return "json-key";
}

function fmt(v: unknown): string {
  if (v === null) return "null";
  if (typeof v === "string") return `"${v}"`;
  return String(v);
}
</script>

<template>
  <div class="json-node" :class="{ 'json-node--root': depth === 0 }">
    <template v-if="isBranch">
      <div class="json-row json-row--branch" @click="toggle">
        <span class="json-arrow">{{ collapsed ? "▶" : "▼" }}</span>
        <span v-if="label" class="json-key">{{ label }}:</span>
        <span class="json-brace">{{ typeLabel }}</span>
      </div>
      <template v-if="!collapsed">
        <JsonTree
          v-for="e in entries"
          :key="e.key"
          :label="e.key"
          :value="e.val"
          :depth="depth + 1"
        />
      </template>
    </template>
    <div v-else class="json-row">
      <span class="json-arrow json-arrow--leaf" />
      <span v-if="label" class="json-key">{{ label }}:</span>
      <span :class="scalarClass(value)">{{ fmt(value) }}</span>
    </div>
  </div>
</template>

<style scoped>
.json-node {
  padding-left: 16px;
}
.json-node--root {
  padding-left: 0;
}
.json-row {
  display: flex;
  align-items: baseline;
  gap: 6px;
  padding: 1px 4px;
  border-radius: var(--radius-sm);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  line-height: 1.6;
}
.json-row--branch {
  cursor: pointer;
}
.json-row--branch:hover {
  background: var(--bg-hover);
}
.json-arrow {
  width: 14px;
  flex-shrink: 0;
  color: var(--text-muted);
  font-size: var(--font-size-xs);
}
.json-arrow--leaf {
  visibility: hidden;
}
.json-key {
  color: var(--info);
}
.json-str {
  color: var(--success);
  word-break: break-all;
}
.json-num {
  color: var(--warning);
}
.json-null {
  color: var(--text-muted);
}
.json-brace {
  color: var(--text-muted);
}
</style>