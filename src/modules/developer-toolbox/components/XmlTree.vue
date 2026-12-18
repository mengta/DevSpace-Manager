<script setup lang="ts">
// Recursive XML tree with expand/collapse.
import { computed, ref } from "vue";
import type { XmlNode } from "../tools/xml/xmlUtils";

const props = defineProps<{
  node: XmlNode;
  depth?: number;
}>();

const depth = computed(() => props.depth ?? 0);
const collapsed = ref(depth.value >= 3);
const hasChildren = computed(() => props.node.children.length > 0);

function toggle() {
  collapsed.value = !collapsed.value;
}
</script>

<template>
  <div class="xmltree-node">
    <div
      class="xmltree-row"
      :class="{ 'xmltree-row--branch': hasChildren }"
      @click="hasChildren && toggle()"
    >
      <span class="xmltree-arrow">{{ hasChildren ? (collapsed ? "▶" : "▼") : "" }}</span>
      <span class="xmltree-tag">&lt;{{ node.name }}</span>
      <span v-for="(v, k) in node.attrs" :key="k" class="xmltree-attr">{{ k }}="{{ v }}"</span>
      <span class="xmltree-tag" v-if="!hasChildren">/&gt;</span>
      <span class="xmltree-tag" v-else>&gt;</span>
      <span v-if="node.text && !hasChildren" class="xmltree-text">{{ node.text }}</span>
    </div>
    <template v-if="hasChildren && !collapsed">
      <XmlTree v-for="(child, i) in node.children" :key="i" :node="child" :depth="depth + 1" />
      <div class="xmltree-row">
        <span class="xmltree-arrow" />
        <span class="xmltree-tag">&lt;/{{ node.name }}&gt;</span>
      </div>
    </template>
    <span v-else-if="hasChildren && collapsed" class="xmltree-text">…</span>
    <span v-else-if="!hasChildren && node.text" class="xmltree-text" />
  </div>
</template>