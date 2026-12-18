<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeEditor from "@/modules/developer-toolbox/components/CodeEditor.vue";
import JsonTree from "@/components/JsonTree.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { useHeavyTask } from "@/modules/developer-toolbox/composables/useHeavyTask";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { formatJson, minifyJson, parseJson, type JsonResult } from "./jsonUtils";
import { formatPathValue, queryJsonPath } from "./jsonPath";
import { toTableModel } from "./jsonTable";
import { diffJsonValues } from "./jsonDiff";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();
const heavy = useHeavyTask();

// Above this size, JSON work runs in the Web Worker to keep the UI responsive.
const HEAVY_THRESHOLD = 200_000;

type JsonMode = "convert" | "tree" | "table" | "path" | "diff";

interface JsonSession {
  input: string;
  output: string;
  mode: JsonMode;
  statusText: string;
  statusKind: "none" | "error" | "success";
  errorLine: number | null;
  pathInput: string;
  diffLeft: string;
  diffRight: string;
}

const s = ctx.session<JsonSession>({
  input: "",
  output: "",
  mode: "convert",
  statusText: "",
  statusKind: "none",
  errorLine: null,
  pathInput: "$",
  diffLeft: "",
  diffRight: "",
});

const SAMPLE = `{
  "name": "DevSpace Manager",
  "version": "0.1.0",
  "tools": ["json", "base64", "jwt"],
  "official": true,
  "stars": 42
}`;

const charCount = computed(() => s.input.length);
const lineCount = computed(() => (s.input ? s.input.split("\n").length : 0));

const parsed = computed(() => (s.input.trim() ? parseJson(s.input) : null));

const treeValue = computed(() => {
  if (s.mode !== "tree") return undefined;
  const p = parsed.value;
  return p?.ok ? p.value : undefined;
});

const tableModel = computed(() => {
  if (s.mode !== "table") return null;
  const p = parsed.value;
  if (!p?.ok) return null;
  return toTableModel(p.value);
});

const pathResult = computed(() => {
  if (s.mode !== "path") return null;
  const p = parsed.value;
  if (!p?.ok) return null;
  return queryJsonPath(p.value, s.pathInput);
});

const diffParsed = computed(() => {
  if (s.mode !== "diff") return null;
  const l = s.diffLeft.trim() ? parseJson(s.diffLeft) : null;
  const r = s.diffRight.trim() ? parseJson(s.diffRight) : null;
  if (!l || !r) return { ready: false, entries: [] };
  if (!l.ok || !r.ok) return { ready: false, entries: [] };
  return { ready: true, entries: diffJsonValues(l.value, r.value) };
});

function fail(err: { line: number; column: number; message: string }): void {
  s.statusText = t("tb.json.error_at", { line: err.line, column: err.column, msg: err.message });
  s.statusKind = "error";
  s.errorLine = err.line;
}

function clearStatus(): void {
  s.statusText = "";
  s.statusKind = "none";
  s.errorLine = null;
}

async function processJson(kind: "format" | "minify"): Promise<JsonResult> {
  if (s.input.length <= HEAVY_THRESHOLD) {
    return kind === "format" ? formatJson(s.input, 2) : minifyJson(s.input);
  }
  try {
    return kind === "format"
      ? await heavy.run<JsonResult>({ kind: "json-format", input: s.input, indent: 2 })
      : await heavy.run<JsonResult>({ kind: "json-minify", input: s.input });
  } catch {
    // Worker unavailable — fall back to synchronous processing.
    return kind === "format" ? formatJson(s.input, 2) : minifyJson(s.input);
  }
}

async function run(kind: "format" | "minify"): Promise<void> {
  clearStatus();
  s.output = "";
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  const result = await processJson(kind);
  if (result.ok) {
    s.output = result.output;
    s.statusText = t("tb.common.done");
    s.statusKind = "success";
    ctx.record(tool.value?.id ?? "json-formatter", kind, s.input.length);
  } else if (result.error) {
    fail(result.error);
  }
}

async function validate(): Promise<void> {
  clearStatus();
  s.output = "";
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  let p: ReturnType<typeof parseJson>;
  if (s.input.length > HEAVY_THRESHOLD) {
    try {
      p = await heavy.run<ReturnType<typeof parseJson>>({ kind: "json-validate", input: s.input });
    } catch {
      p = parseJson(s.input);
    }
  } else {
    p = parseJson(s.input);
  }
  if (p.ok) {
    s.statusText = t("tb.json.valid");
    s.statusKind = "success";
  } else {
    fail(p.error!);
  }
}

function runPath(): void {
  clearStatus();
  const p = parsed.value;
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  if (!p?.ok) {
    fail(p!.error!);
    return;
  }
  const r = queryJsonPath(p.value, s.pathInput);
  if (!r.ok) {
    s.statusText = t("tb.json.path_invalid") + (r.error ? `: ${r.error}` : "");
    s.statusKind = "error";
    return;
  }
  s.statusText = t("tb.json.path_matches", { n: r.values!.length });
  s.statusKind = "success";
  ctx.record(tool.value?.id ?? "json-formatter", "jsonpath", s.input.length);
}

function runDiff(): void {
  clearStatus();
  const d = diffParsed.value;
  if (!d?.ready) {
    s.statusText = t("tb.json.diff_needs_valid");
    s.statusKind = "error";
    return;
  }
  s.statusText = t("tb.json.diff_done", { n: d.entries.length });
  s.statusKind = "success";
  ctx.record(tool.value?.id ?? "json-formatter", "diff", s.diffLeft.length + s.diffRight.length);
}

function setMode(mode: JsonMode): void {
  s.mode = mode;
  clearStatus();
}

function runPrimary(): void {
  if (s.mode === "path") runPath();
  else if (s.mode === "diff") runDiff();
  else run("format");
}
ctx.registerMainAction(runPrimary);

function loadSample(): void {
  s.input = SAMPLE;
  s.diffLeft = SAMPLE;
  s.diffRight = `{
  "name": "DevSpace Manager",
  "version": "0.2.0",
  "tools": ["json", "base64", "jwt", "xml"],
  "official": true,
  "stars": 43
}`;
  clearStatus();
  s.output = "";
}

function clearAll(): void {
  s.input = "";
  s.output = "";
  s.diffLeft = "";
  s.diffRight = "";
  clearStatus();
}

async function pasteInput(): Promise<void> {
  const text = await pasteFromClipboard();
  if (text !== null) s.input = text;
  else {
    s.statusText = t("tb.err.clipboard_read_failed");
    s.statusKind = "error";
  }
}

async function copyInput(): Promise<void> {
  if (await copyToClipboard(s.input)) {
    s.statusText = t("tb.common.copied");
    s.statusKind = "success";
  }
}

async function copyOutput(): Promise<void> {
  if (await copyToClipboard(s.output)) {
    s.statusText = t("tb.common.copied");
    s.statusKind = "success";
  }
}

function swapInOut(): void {
  const tmp = s.input;
  s.input = s.output;
  s.output = tmp;
}
</script>

<template>
  <ToolWorkspace v-if="tool" :tool="tool">
    <ToolToolbar
      :has-input="!!s.input"
      :has-output="!!s.output"
      swapable
      @clear="clearAll"
      @paste="pasteInput"
      @copy-input="copyInput"
      @copy-output="copyOutput"
      @sample="loadSample"
      @swap="swapInOut"
    />

    <div class="tool-actions">
      <button
        v-for="m in ['convert', 'tree', 'table', 'path', 'diff'] as const"
        :key="m"
        class="tool-act"
        :class="{ 'tool-act--active': s.mode === m }"
        @click="setMode(m)"
      >
        {{ t(`tb.json.mode_${m}`) }}
      </button>
    </div>

    <!-- Convert: format / minify / validate -->
    <template v-if="s.mode === 'convert'">
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="run('format')">{{ t("tb.json.format") }}</button>
        <button class="tool-act" @click="run('minify')">{{ t("tb.json.minify") }}</button>
        <button class="tool-act" @click="validate">{{ t("tb.json.validate") }}</button>
      </div>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
          <CodeEditor v-model="s.input" language="json" :error-line="s.errorLine" :min-height="220" :placeholder="t('tb.json.input_placeholder')" />
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">{{ t("tb.common.output") }}</div>
          <CodeEditor v-model="s.output" language="json" readonly :min-height="220" />
        </div>
      </div>
    </template>

    <!-- Tree -->
    <template v-else-if="s.mode === 'tree'">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeEditor v-model="s.input" language="json" :error-line="s.errorLine" :min-height="180" :placeholder="t('tb.json.input_placeholder')" />
      </div>
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.json.tree") }}</div>
        <div class="tool-tree tool-tree--tall">
          <JsonTree v-if="treeValue !== undefined" :value="treeValue" />
          <span v-else class="tool-stat">{{ t("tb.json.tree_needs_valid") }}</span>
        </div>
      </div>
    </template>

    <!-- Table -->
    <template v-else-if="s.mode === 'table'">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeEditor v-model="s.input" language="json" :error-line="s.errorLine" :min-height="160" :placeholder="t('tb.json.input_placeholder')" />
      </div>
      <div v-if="tableModel" class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.json.table") }}</div>
        <div class="tool-tree tool-tree--tall tool-table-wrap">
          <table class="tool-table">
            <thead>
              <tr><th v-for="c in tableModel.columns" :key="c">{{ c }}</th></tr>
            </thead>
            <tbody>
              <tr v-for="(row, ri) in tableModel.rows" :key="ri">
                <td v-for="(cell, ci) in row" :key="ci">{{ cell }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
      <div v-else class="tool-note">{{ t("tb.json.tree_needs_valid") }}</div>
    </template>

    <!-- JSONPath -->
    <template v-else-if="s.mode === 'path'">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeEditor v-model="s.input" language="json" :error-line="s.errorLine" :min-height="140" :placeholder="t('tb.json.input_placeholder')" />
      </div>
      <div class="tool-field">
        <div class="tool-row">
          <span class="tool-row__label">JSONPath</span>
          <input v-model="s.pathInput" class="tool-input tool-input--path" spellcheck="false" @keydown.enter="runPath" />
          <button class="tool-act tool-act--primary" @click="runPath">{{ t("tb.json.run_path") }}</button>
        </div>
        <div class="tool-stat">{{ t("tb.json.path_hint") }}</div>
      </div>
      <div v-if="pathResult?.ok" class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.json.path_result", { n: pathResult.values!.length }) }}</div>
        <div class="tool-tree tool-tree--tall">
          <div v-for="(v, i) in pathResult.values" :key="i" class="tool-kv">
            <span class="tool-kv__key">{{ i }}</span>
            <span class="tool-kv__value">{{ formatPathValue(v) }}</span>
          </div>
        </div>
      </div>
    </template>

    <!-- Diff -->
    <template v-else>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">{{ t("tb.diff.original") }} (JSON)</div>
          <CodeEditor v-model="s.diffLeft" language="json" :min-height="160" :placeholder="t('tb.diff.original_placeholder')" />
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">{{ t("tb.diff.modified") }} (JSON)</div>
          <CodeEditor v-model="s.diffRight" language="json" :min-height="160" :placeholder="t('tb.diff.modified_placeholder')" />
        </div>
      </div>
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="runDiff">{{ t("tb.json.diff_run") }}</button>
      </div>
      <div v-if="diffParsed?.ready" class="tool-pane">
        <div class="tool-pane__label">
          {{ t("tb.json.diff_result", { n: diffParsed.entries.length }) }}
        </div>
        <div class="tool-tree tool-tree--tall">
          <div v-for="(e, i) in diffParsed.entries" :key="i" class="tool-kv">
            <span class="tool-badge" :class="e.op === 'add' ? 'tool-badge--success' : e.op === 'remove' ? 'tool-badge--danger' : 'tool-badge--warning'">
              {{ e.op }}
            </span>
            <span class="tool-kv__key tool-kv__key--path">{{ e.path }}</span>
            <span class="tool-kv__value">
              <template v-if="e.op !== 'add'">- {{ e.from }}</template>
              <template v-if="e.op === 'change'"> → </template>
              <template v-if="e.op !== 'remove'">+ {{ e.to }}</template>
            </span>
          </div>
        </div>
      </div>
    </template>

    <template #footer>
      <span :class="s.statusKind === 'error' ? 'tool-status tool-status--error' : s.statusKind === 'success' ? 'tool-status tool-status--success' : 'tool-status'">
        {{ s.statusText || t("tb.common.ready") }}
      </span>
      <span class="tool-stat">{{ t("tb.common.chars", { n: charCount }) }}</span>
      <span class="tool-stat">{{ t("tb.common.lines", { n: lineCount }) }}</span>
    </template>
  </ToolWorkspace>
</template>