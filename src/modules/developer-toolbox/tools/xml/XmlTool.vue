<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeEditor from "@/modules/developer-toolbox/components/CodeEditor.vue";
import XmlTree from "@/modules/developer-toolbox/components/XmlTree.vue";
import type { XmlNode } from "./xmlUtils";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { formatXml, minifyXml, parseXml, queryXPath, toXmlTree } from "./xmlUtils";
import { jsonToXml, xmlToJson } from "./xmlJson";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

type XmlMode = "convert" | "tree" | "xpath" | "tojson" | "fromjson";

interface XmlSession {
  input: string;
  output: string;
  mode: XmlMode;
  statusText: string;
  statusKind: "none" | "error" | "success";
  errorLine: number | null;
  xpathInput: string;
}

const s = ctx.session<XmlSession>({
  input: "",
  output: "",
  mode: "convert",
  statusText: "",
  statusKind: "none",
  errorLine: null,
  xpathInput: "//book/title",
});

const SAMPLE = `<?xml version="1.0" encoding="UTF-8"?>
<project version="1.0"><name>DevSpace Manager</name><tools><tool name="json" active="true"/><tool name="base64" active="false"/></tools><official>true</official></project>`;

const charCount = computed(() => s.input.length);
const lineCount = computed(() => (s.input ? s.input.split("\n").length : 0));

const treeRoot = computed<XmlNode | undefined>(() => {
  if (s.mode !== "tree" || !s.input.trim()) return undefined;
  const parsed = parseXml(s.input);
  return parsed.ok ? toXmlTree(parsed.doc) : undefined;
});

const xpathResult = computed(() => {
  if (s.mode !== "xpath" || !s.input.trim()) return null;
  return queryXPath(s.input, s.xpathInput);
});

function setError(err: { line: number; column: number; message: string }): void {
  s.statusText = t("tb.xml.error_at", { line: err.line, column: err.column, msg: err.message });
  s.statusKind = "error";
  s.errorLine = err.line;
}

function clearStatus(): void {
  s.statusText = "";
  s.statusKind = "none";
  s.errorLine = null;
}

function run(kind: "format" | "minify"): void {
  clearStatus();
  s.output = "";
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  const result = kind === "format" ? formatXml(s.input, 2) : minifyXml(s.input);
  if (result.ok) {
    s.output = result.output;
    s.statusText = t("tb.common.done");
    s.statusKind = "success";
    ctx.record(tool.value?.id ?? "xml-formatter", kind, s.input.length);
  } else if (result.error) {
    setError(result.error);
  }
}

function validate(): void {
  clearStatus();
  s.output = "";
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  const parsed = parseXml(s.input);
  if (parsed.ok) {
    s.statusText = t("tb.xml.valid");
    s.statusKind = "success";
  } else {
    setError(parsed.error!);
  }
}

function runXPath(): void {
  clearStatus();
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  const r = xpathResult.value;
  if (!r) return;
  if (!r.ok) {
    s.statusText = t("tb.xml.xpath_invalid") + (r.error ? `: ${r.error}` : "");
    s.statusKind = "error";
    return;
  }
  s.statusText = t("tb.xml.xpath_matches", { n: r.count ?? 0 });
  s.statusKind = "success";
  ctx.record(tool.value?.id ?? "xml-formatter", "xpath", s.input.length);
}

function convertToJson(): void {
  clearStatus();
  s.output = "";
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  const parsed = parseXml(s.input);
  if (!parsed.ok) {
    setError(parsed.error!);
    return;
  }
  const r = xmlToJson(parsed.doc);
  if (!r.ok) {
    s.statusText = r.error ?? "conversion failed";
    s.statusKind = "error";
    return;
  }
  s.output = JSON.stringify(r.value, null, 2);
  s.statusText = t("tb.common.done");
  s.statusKind = "success";
  ctx.record(tool.value?.id ?? "xml-formatter", "to-json", s.input.length);
}

function convertFromJson(): void {
  clearStatus();
  s.output = "";
  if (!s.input.trim()) {
    s.statusText = t("tb.err.empty_input");
    s.statusKind = "error";
    return;
  }
  let value: unknown;
  try {
    value = JSON.parse(s.input);
  } catch {
    s.statusText = t("tb.json.error_plain");
    s.statusKind = "error";
    return;
  }
  const r = jsonToXml(value);
  if (!r.ok) {
    s.statusText = r.error ?? "conversion failed";
    s.statusKind = "error";
    return;
  }
  const formatted = formatXml(r.xml!, 2);
  s.output = formatted.ok ? formatted.output : r.xml!;
  s.statusText = t("tb.common.done");
  s.statusKind = "success";
  ctx.record(tool.value?.id ?? "xml-formatter", "from-json", s.input.length);
}

function setMode(mode: XmlMode): void {
  s.mode = mode;
  clearStatus();
}

function runPrimary(): void {
  if (s.mode === "xpath") runXPath();
  else if (s.mode === "tojson") convertToJson();
  else if (s.mode === "fromjson") convertFromJson();
  else run("format");
}
ctx.registerMainAction(runPrimary);

function loadSample(): void {
  s.input = SAMPLE;
  clearStatus();
  s.output = "";
}

function clearAll(): void {
  s.input = "";
  s.output = "";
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
        v-for="m in ['convert', 'tree', 'xpath', 'tojson', 'fromjson'] as const"
        :key="m"
        class="tool-act"
        :class="{ 'tool-act--active': s.mode === m }"
        @click="setMode(m)"
      >
        {{ t(`tb.xml.mode_${m}`) }}
      </button>
    </div>

    <template v-if="s.mode === 'convert'">
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="run('format')">{{ t("tb.xml.format") }}</button>
        <button class="tool-act" @click="run('minify')">{{ t("tb.xml.minify") }}</button>
        <button class="tool-act" @click="validate">{{ t("tb.xml.validate") }}</button>
      </div>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
          <CodeEditor v-model="s.input" language="xml" :error-line="s.errorLine" :min-height="220" :placeholder="t('tb.xml.input_placeholder')" />
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">{{ t("tb.common.output") }}</div>
          <CodeEditor v-model="s.output" language="xml" readonly :min-height="220" />
        </div>
      </div>
    </template>

    <template v-else-if="s.mode === 'tree'">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeEditor v-model="s.input" language="xml" :error-line="s.errorLine" :min-height="160" :placeholder="t('tb.xml.input_placeholder')" />
      </div>
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.xml.tree") }}</div>
        <div class="tool-tree tool-tree--tall">
          <XmlTree v-if="treeRoot" :node="treeRoot" />
          <span v-else class="tool-stat">{{ t("tb.xml.tree_needs_valid") }}</span>
        </div>
      </div>
    </template>

    <template v-else-if="s.mode === 'xpath'">
      <div class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.common.input") }}</div>
        <CodeEditor v-model="s.input" language="xml" :error-line="s.errorLine" :min-height="140" :placeholder="t('tb.xml.input_placeholder')" />
      </div>
      <div class="tool-field">
        <div class="tool-row">
          <span class="tool-row__label">XPath</span>
          <input v-model="s.xpathInput" class="tool-input tool-input--path" spellcheck="false" @keydown.enter="runXPath" />
          <button class="tool-act tool-act--primary" @click="runXPath">{{ t("tb.xml.run_xpath") }}</button>
        </div>
        <div class="tool-stat">{{ t("tb.xml.xpath_hint") }}</div>
      </div>
      <div v-if="xpathResult?.ok" class="tool-pane">
        <div class="tool-pane__label">{{ t("tb.xml.xpath_result", { n: xpathResult.count ?? 0 }) }}</div>
        <div class="tool-tree tool-tree--tall">
          <div v-for="(r, i) in xpathResult.results" :key="i" class="tool-kv">
            <span class="tool-kv__key">{{ i }}</span>
            <span class="tool-kv__value">{{ r }}</span>
          </div>
        </div>
      </div>
    </template>

    <template v-else-if="s.mode === 'tojson'">
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="convertToJson">{{ t("tb.xml.to_json") }}</button>
      </div>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">XML</div>
          <CodeEditor v-model="s.input" language="xml" :error-line="s.errorLine" :min-height="200" :placeholder="t('tb.xml.input_placeholder')" />
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">JSON</div>
          <CodeEditor v-model="s.output" language="json" readonly :min-height="200" />
        </div>
      </div>
    </template>

    <template v-else>
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="convertFromJson">{{ t("tb.xml.from_json") }}</button>
      </div>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">JSON</div>
          <CodeEditor v-model="s.input" language="json" :min-height="200" :placeholder="t('tb.json.input_placeholder')" />
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">XML</div>
          <CodeEditor v-model="s.output" language="xml" readonly :min-height="200" />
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