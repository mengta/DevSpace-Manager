<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeInput from "@/modules/developer-toolbox/components/CodeInput.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { escapeTransform, type EscapeDirection, type EscapeMode } from "./escapeUtils";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

interface EscapeSession {
  input: string;
  output: string;
  statusText: string;
  statusKind: "none" | "error" | "success";
  mode: EscapeMode;
  direction: "encode" | "decode";
}

const s = ctx.session<EscapeSession>({
  input: "",
  output: "",
  statusText: "",
  statusKind: "none",
  mode: "json",
  direction: "encode",
});

const SAMPLES: Record<EscapeMode, string> = {
  json: 'He said: "line1\nline2\tend" — C:\\path',
  html: '<div class="a">Tom & Jerry <3</div>',
  xml: '<note to="Bob">a < b & c > d</note>',
  urlcomponent: "查询参数 value=中文 text&more",
};

const charCount = computed(() => s.input.length);

function report(kind: "error" | "success", text: string): void {
  s.statusText = text;
  s.statusKind = kind;
}

function loadSample(): void {
  s.input = SAMPLES[s.mode];

  s.statusText = "";
  s.statusKind = "none";
}

function run(dir: EscapeDirection): void {
  s.direction = dir;
  s.statusText = "";
  s.statusKind = "none";
  if (!s.input.trim()) {
    report("error", t("tb.err.empty_input"));
    return;
  }
  const result = escapeTransform(s.input, s.mode, dir);
  if (result.ok) {
    s.output = result.output;
    report("success", t("tb.common.done"));
    ctx.record(tool.value?.id ?? "escape", dir, s.input.length);
  } else {
    s.output = "";
    report("error", t("tb.escape.errors." + (result.error ?? "invalid")));
  }
}

function clearAll(): void {
  s.input = "";
  s.output = "";
  s.statusText = "";
  s.statusKind = "none";
}

async function pasteInput(): Promise<void> {
  const text = await pasteFromClipboard();
  if (text !== null) s.input = text;
  else report("error", t("tb.err.clipboard_read_failed"));
}

async function copyInput(): Promise<void> {
  if (await copyToClipboard(s.input)) report("success", t("tb.common.copied"));
}

async function copyOutput(): Promise<void> {
  if (await copyToClipboard(s.output)) report("success", t("tb.common.copied"));
}

function swapInOut(): void {
  const tmp = s.input;
  s.input = s.output;
  s.output = tmp;
}
ctx.registerMainAction(() => run("encode"));

const modes: { value: EscapeMode; labelKey: string }[] = [
  { value: "json", labelKey: "tb.escape.mode_json" },
  { value: "html", labelKey: "tb.escape.mode_html" },
  { value: "xml", labelKey: "tb.escape.mode_xml" },
  { value: "urlcomponent", labelKey: "tb.escape.mode_url" },
];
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

    <div class="tool-row">
      <span class="tool-row__label">{{ t("tb.escape.mode") }}</span>
      <select v-model="s.mode" class="tool-select">
        <option v-for="m in modes" :key="m.value" :value="m.value">{{ t(m.labelKey) }}</option>
      </select>
      <div class="tool-actions" style="margin-bottom: 0">
        <button
          class="tool-act"
          :class="{ 'tool-act--primary': s.direction === 'encode' }"
          @click="run('encode')"
        >
          {{ t("tb.escape.encode") }}
        </button>
        <button
          class="tool-act"
          :class="{ 'tool-act--primary': s.direction === 'decode' }"
          @click="run('decode')"
        >
          {{ t("tb.escape.decode") }}
        </button>
      </div>
    </div>

    <div class="tool-panes">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeInput v-model="s.input" :placeholder="t('tb.escape.input_placeholder')" />
      </div>
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.output") }}</div>
        <CodeInput v-model="s.output" readonly />
      </div>
    </div>

    <template #footer>
      <span :class="s.statusKind === 'error' ? 'tool-status tool-status--error' : s.statusKind === 'success' ? 'tool-status tool-status--success' : 'tool-status'">
        {{ s.statusText || t("tb.common.ready") }}
      </span>
      <span class="tool-stat">{{ t("tb.common.chars", { n: charCount }) }}</span>
    </template>
  </ToolWorkspace>
</template>