<script setup lang="ts">
// Unified inline SVG icon set for the toolbox — one visual style, no icon library.
const props = withDefaults(
  defineProps<{
    name: string;
    size?: number;
  }>(),
  { size: 20 }
);

const paths: Record<string, string> = {
  json: "M9 4C7.5 4 7.5 6 7.5 7.5c0 1.6-.5 3-2.5 4.5 2 1.5 2.5 2.9 2.5 4.5C7.5 18 7.5 20 9 20",
  json2: "M15 4c1.5 0 1.5 2 1.5 3.5 0 1.6.5 3 2.5 4.5-2 1.5-2.5 2.9-2.5 4.5 0 1.5 0 3.5-1.5 3.5",
  xml: "M8.5 8l-4 4 4 4M15.5 8l4 4-4 4M13.2 5.5l-2.4 13",
  diff: "M4 5h7v14H4zM13 5h7v7h-7z",
  base64: "M4 4.5h6.5v6.5H4zM13.5 4.5H20V11h-6.5zM4 13.5h6.5V20H4z",
  base64plus: "M16.5 14v6M13.5 17h6",
  url: "M9.5 14.5l5-5",
  url1: "M11 6.5l1.7-1.7a3.9 3.9 0 015.5 5.5L16.5 12",
  url2: "M13 17.5l-1.7 1.7a3.9 3.9 0 01-5.5-5.5L7.5 12",
  escape: "M10 6l4 12M4.5 8.5L3 12l1.5 3.5M19.5 8.5L21 12l-1.5 3.5",
  jwt: "M12 3l7.5 3v5.6c0 4.6-3.1 7.7-7.5 9.4-4.4-1.7-7.5-4.8-7.5-9.4V6z",
  jwtcheck: "M8.8 12.2l2.2 2.2 4.2-4.4",
  time: "M12 4a8 8 0 100 16 8 8 0 000-16zM12 8v4.2l3 2.8",
  replace: "M10.5 10.5a5 5 0 10-10 0 5 5 0 0010 0z",
  replace2: "M7 5.5a5 5 0 100 10 5 5 0 000-10zM10.7 15.7l3.8 3.8",
  replace3: "M14.5 10.5h6M17.5 7.5v6",
  copy: "M8.5 8.5h11v11h-11z",
  copy2: "M5.5 15.5v-11h11",
  star: "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1.1 5.8-5.3-2.8-5.3 2.8 1.1-5.8L3.5 9.7l5.9-.8z",
};
</script>

<template>
  <svg
    class="tool-icon"
    :width="props.size"
    :height="props.size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path v-if="name === 'json'" :d="paths.json" />
    <path v-if="name === 'json'" :d="paths.json2" />
    <template v-if="name === 'xml'"><path :d="paths.xml" /></template>
    <template v-else-if="name === 'diff'">
      <path :d="paths.diff" />
      <path d="M16 8.5h1M16 9.5v.01" />
    </template>
    <template v-else-if="name === 'base64'">
      <path :d="paths.base64" />
      <path :d="paths.base64plus" />
    </template>
    <template v-else-if="name === 'url'">
      <path :d="paths.url" />
      <path :d="paths.url1" />
      <path :d="paths.url2" />
    </template>
    <template v-else-if="name === 'escape'"><path :d="paths.escape" /></template>
    <template v-else-if="name === 'jwt'">
      <path :d="paths.jwt" />
      <path :d="paths.jwtcheck" />
    </template>
    <template v-else-if="name === 'time'"><path :d="paths.time" /></template>
    <template v-else-if="name === 'replace'">
      <path :d="paths.replace2" />
      <path :d="paths.replace3" />
    </template>
    <!-- Fallback for tools without a dedicated icon yet (generic wrench/gear). -->
    <template v-else>
      <circle cx="12" cy="12" r="3.2" />
      <path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" />
    </template>
  </svg>
</template>

<style scoped>
.tool-icon {
  display: inline-block;
  flex-shrink: 0;
  color: var(--accent);
}
</style>