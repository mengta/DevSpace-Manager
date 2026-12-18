<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeInput from "@/modules/developer-toolbox/components/CodeInput.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { urlTransform, type UrlMode } from "./urlUtils";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

interface UrlSession {
  input: string;
  output: string;
  statusText: string;
  statusKind: "none" | "error" | "success";
  warning: boolean;
  mode: UrlMode;
}

const s = ctx.session<UrlSession>({
  input: "",
  output: "",
  statusText: "",
  statusKind: "none",
  warning: false,
  mode: "component",
});

const SAMPLE = "https://example.com/search?q=开发者工具箱&page=2&filter=a+b";

const charCount = computed(() => s.input.length);

function report(kind: "error" | "success", text: string): void {
  s.statusText = text;
  s.statusKind = kind;
}

function run(direction: "encode" | "decode"): void {
  s.statusText = "";
  s.statusKind = "none";
  s.warning = false;
  if (!s.input.trim()) {
    report("error", t("tb.err.empty_input"));
    return;
  }
  const result = urlTransform(s.input, s.mode, direction);
  if (result.ok) {
    s.output = result.output;
    report("success", t("tb.common.done"));
    if (result.warning) s.warning = true;
    ctx.record(tool.value?.id ?? "url-codec", direction, s.input.length);
  } else {
    s.output = "";
    report("error", t("tb.url.invalid"));
  }
}

function loadSample(): void {
  s.input = SAMPLE;
  s.statusText = "";
  s.statusKind = "none";
  s.warning = false;
}

function clearAll(): void {
  s.input = "";
  s.output = "";
  s.statusText = "";
  s.statusKind = "none";
  s.warning = false;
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
      <span class="tool-row__label">{{ t("tb.url.mode") }}</span>
      <select v-model="s.mode" class="tool-select">
        <option value="component">{{ t("tb.url.mode_component") }}</option>
        <option value="full">{{ t("tb.url.mode_full") }}</option>
      </select>
      <div class="tool-actions" style="margin-bottom: 0">
        <button class="tool-act tool-act--primary" @click="run('encode')">{{ t("tb.url.encode") }}</button>
        <button class="tool-act" @click="run('decode')">{{ t("tb.url.decode") }}</button>
      </div>
    </div>

    <div v-if="s.warning" class="tool-note">{{ t("tb.url.stray_percent") }}</div>

    <div class="tool-panes">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeInput v-model="s.input" :placeholder="t('tb.url.input_placeholder')" />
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