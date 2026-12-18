<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeEditor from "@/modules/developer-toolbox/components/CodeEditor.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { useHeavyTask } from "@/modules/developer-toolbox/composables/useHeavyTask";
import { pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { diffLines, type DiffResult } from "./diffUtils";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();
const heavy = useHeavyTask();

interface DiffSession {
  left: string;
  right: string;
  statusText: string;
  result: DiffResult | null;
}

const s = ctx.session<DiffSession>({ left: "", right: "", statusText: "", result: null });

const SAMPLE_LEFT = `# config.yaml
name: devspace
version: 0.1.0
debug: false`;

const SAMPLE_RIGHT = `# config.yaml
name: devspace
version: 0.2.0
debug: true
feature: toolbox`;

// Debounced diffing; very large texts are computed in the Web Worker so the
// editor stays responsive while typing.
const DEBOUNCE_MS = 120;
const HEAVY_THRESHOLD = 100_000;
const RENDER_LIMIT = 2000;

let timer: number | undefined;
let seqToken = 0;

watch(
  [() => s.left, () => s.right],
  ([l, r]) => {
    window.clearTimeout(timer);
    const token = ++seqToken;
    if (!l && !r) {
      s.result = null;
      return;
    }
    timer = window.setTimeout(async () => {
      let result: DiffResult;
      if (l.length + r.length > HEAVY_THRESHOLD) {
        try {
          result = await heavy.run<DiffResult>({ kind: "diff-lines", left: l, right: r });
        } catch {
          result = diffLines(l, r);
        }
      } else {
        result = diffLines(l, r);
      }
      // Ignore stale results if the inputs changed while computing.
      if (token === seqToken) s.result = result;
    }, DEBOUNCE_MS);
  },
  { immediate: true }
);

onBeforeUnmount(() => window.clearTimeout(timer));

const changed = computed(() => (s.result ? s.result.added + s.result.removed : 0));
const visibleLines = computed(() => (s.result ? s.result.lines.slice(0, RENDER_LIMIT) : []));
const truncated = computed(() => (s.result ? s.result.lines.length > RENDER_LIMIT : false));

function runDiff(): void {
  s.statusText = t("tb.diff.changed", { n: changed.value });
  ctx.record(tool.value?.id ?? "text-diff", "diff", s.left.length + s.right.length);
}
ctx.registerMainAction(runDiff);

function loadSample(): void {
  s.left = SAMPLE_LEFT;
  s.right = SAMPLE_RIGHT;
  s.statusText = "";
}

function clearAll(): void {
  s.left = "";
  s.right = "";
  s.statusText = "";
  s.result = null;
}

async function pasteLeft(): Promise<void> {
  const text = await pasteFromClipboard();
  if (text !== null) s.left = text;
}

async function pasteRight(): Promise<void> {
  const text = await pasteFromClipboard();
  if (text !== null) s.right = text;
}

function swapSides(): void {
  const tmp = s.left;
  s.left = s.right;
  s.right = tmp;
}
</script>

<template>
  <ToolWorkspace v-if="tool" :tool="tool">
    <ToolToolbar
      :has-input="!!(s.left || s.right)"
      :has-output="false"
      swapable
      @clear="clearAll"
      @paste="pasteLeft"
      @copy-input="() => {}"
      @copy-output="() => {}"
      @sample="loadSample"
      @swap="swapSides"
    />

    <div class="tool-panes">
      <div class="tool-pane">
        <div class="tool-pane__label">
          {{ t("tb.diff.original") }}
          <button class="tool-pane__mode" @click="pasteLeft">{{ t("tb.common.paste") }}</button>
        </div>
        <CodeEditor v-model="s.left" language="text" :min-height="200" :placeholder="t('tb.diff.original_placeholder')" />
      </div>
      <div class="tool-pane">
        <div class="tool-pane__label">
          {{ t("tb.diff.modified") }}
          <button class="tool-pane__mode" @click="pasteRight">{{ t("tb.common.paste") }}</button>
        </div>
        <CodeEditor v-model="s.right" language="text" :min-height="200" :placeholder="t('tb.diff.modified_placeholder')" />
      </div>
    </div>

    <div v-if="s.result" class="tool-pane">
      <div class="tool-pane__label">
        {{ t("tb.diff.result") }}
        <span class="tool-badge tool-badge--success">+{{ s.result.added }}</span>
        <span class="tool-badge tool-badge--danger">-{{ s.result.removed }}</span>
        <button class="tool-pane__mode" @click="runDiff">{{ t("tb.common.run") }}</button>
      </div>
      <div class="tool-tree tool-tree--tall">
        <div
          v-for="(line, i) in visibleLines"
          :key="i"
          class="diff-line"
          :class="line.op === 'add' ? 'diff-line--add' : line.op === 'remove' ? 'diff-line--remove' : ''"
        >
          <span class="diff-line__no">{{ line.left ?? "" }}</span>
          <span class="diff-line__no">{{ line.right ?? "" }}</span>
          <span class="diff-line__text">{{ line.op === "add" ? "+" : line.op === "remove" ? "-" : " " }}{{ line.text }}</span>
        </div>
        <div v-if="truncated" class="tool-stat" style="padding: var(--space-2)">
          {{ t("tb.diff.truncated", { n: RENDER_LIMIT }) }}
        </div>
      </div>
    </div>

    <template #footer>
      <span class="tool-status">{{ s.statusText || t("tb.diff.changed", { n: changed }) }}</span>
    </template>
  </ToolWorkspace>
</template>