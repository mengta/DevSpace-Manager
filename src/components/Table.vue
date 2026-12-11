<script setup lang="ts" generic="T">

export interface TableColumn<K extends string> {
  key: K;
  title: string;
  width?: string;
  align?: "left" | "center" | "right";
}

withDefaults(
  defineProps<{
    columns: TableColumn<string>[];
    rows: T[];
    rowKey: (row: T) => string;
    emptyText?: string;
  }>(),
  { emptyText: "暂无数据" }
);

const alignClass = (align?: string) => (align ? `ds-table__cell--${align}` : "");
</script>

<template>
  <div class="ds-table">
    <div class="ds-table__head">
      <div
        v-for="col in columns"
        :key="col.key"
        class="ds-table__cell ds-table__cell--head"
        :class="alignClass(col.align)"
        :style="{ width: col.width }"
      >
        {{ col.title }}
      </div>
    </div>
    <div class="ds-table__body">
      <div v-if="rows.length === 0" class="ds-table__empty">{{ emptyText }}</div>
      <div
        v-for="row in rows"
        :key="rowKey(row)"
        class="ds-table__row"
      >
        <div
          v-for="col in columns"
          :key="col.key"
          class="ds-table__cell"
          :class="alignClass(col.align)"
          :style="{ width: col.width }"
        >
          <slot :name="`cell-${col.key}`" :row="row">
            {{ (row as Record<string, unknown>)[col.key] }}
          </slot>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ds-table {
  width: 100%;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  overflow: hidden;
  background: var(--bg-surface);
}
.ds-table__head {
  display: flex;
  background: var(--bg-surface-2);
  border-bottom: 1px solid var(--border-default);
}
.ds-table__body {
  max-height: 480px;
  overflow-y: auto;
}
.ds-table__row {
  display: flex;
  border-bottom: 1px solid var(--border-default);
  transition: background 0.1s;
}
.ds-table__row:hover {
  background: var(--bg-hover);
}
.ds-table__row:last-child {
  border-bottom: none;
}
.ds-table__cell {
  flex: 1;
  padding: var(--space-2) var(--space-3);
  font-size: var(--font-size-base);
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ds-table__cell--head {
  font-weight: 600;
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.ds-table__cell--center {
  text-align: center;
}
.ds-table__cell--right {
  text-align: right;
}
.ds-table__empty {
  padding: var(--space-6);
  text-align: center;
  color: var(--text-muted);
  font-size: var(--font-size-base);
}
</style>