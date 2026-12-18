<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeEditor from "@/modules/developer-toolbox/components/CodeEditor.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { countMatches, replaceAll } from "./textUtils";
import {
  dedupeLines,
  removeEmptyLines,
  reverseLines,
  sortLines,
  textStats,
} from "./textOps";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

interface TextSession {
  text: string;
  find: string;
  replacement: string;
  caseSensitive: boolean;
  useRegex: boolean;
  ignoreCaseSort: boolean;
  numericSort: boolean;
  statusText: string;
  statusKind: "none" | "error" | "success";
}

const s = ctx.session<TextSession>({
  text: "",
  find: "",
  replacement: "",
  caseSensitive: false,
  useRegex: false,
  ignoreCaseSort: false,
  numericSort: false,
  statusText: "",
  statusKind: "none",
});

const SAMPLE = `# DevSpace Manager
DevSpace Manager is a desktop toolbox.
devspace manager runs locally.
banana 10
apple 2
banana
apple
DevSpace-Manager v0.1.0`;

const matchResult = computed(() =>
  countMatches(s.text, s.find, { caseSensitive: s.caseSensitive, useRegex: s.useRegex })
);
const matchCount = computed(() => (s.find ? matchResult.value.matches : 0));
const regexError = computed(() => (!s.find || matchResult.value.ok ? "" : t("tb.replace.invalid_regex")));

const stats = computed(() => textStats(s.text));

function report(kind: "error" | "success", text: string): void {
  s.statusText = text;
  s.statusKind = kind;
}

function ok(text = t("tb.common.done")): void {
  report("success", text);
}

function fail(text: string): void {
  report("error", text);
}

function doReplace(): void {
  if (!s.find) {
    fail(t("tb.replace.find_empty"));
    return;
  }
  const result = replaceAll(s.text, s.find, s.replacement, {
    caseSensitive: s.caseSensitive,
    useRegex: s.useRegex,
  });
  if (result.ok) {
    s.text = result.output;
    ok(t("tb.replace.replaced", { n: result.matches }));
    ctx.record(tool.value?.id ?? "find-replace", "replace", s.text.length);
  } else {
    fail(t("tb.replace.invalid_regex"));
  }
}

function applyLineOp(op: "dedupe" | "sort-asc" | "sort-desc" | "reverse" | "remove-empty"): void {
  const opts = { ignoreCase: s.ignoreCaseSort, numeric: s.numericSort, trimBeforeCompare: false };
  const before = s.text;
  s.text =
    op === "dedupe"
      ? dedupeLines(before, opts)
      : op === "sort-asc"
        ? sortLines(before, "asc", opts)
        : op === "sort-desc"
          ? sortLines(before, "desc", opts)
          : op === "reverse"
            ? reverseLines(before)
            : removeEmptyLines(before);
  ok(t(`tb.replace.op_${op}`));
  ctx.record(tool.value?.id ?? "find-replace", op, before.length);
}

function loadSample(): void {
  s.text = SAMPLE;
  s.find = "manager";
  s.replacement = "工具箱";
  s.statusText = "";
  s.statusKind = "none";
}

function clearAll(): void {
  s.text = "";
  s.find = "";
  s.replacement = "";
  s.statusText = "";
  s.statusKind = "none";
}

async function pasteInput(): Promise<void> {
  const paste = await pasteFromClipboard();
  if (paste !== null) s.text = paste;
  else fail(t("tb.err.clipboard_read_failed"));
}

async function copyText(): Promise<void> {
  if (await copyToClipboard(s.text)) ok(t("tb.common.copied"));
}

function runPrimary(): void {
  doReplace();
}
ctx.registerMainAction(runPrimary);
</script>

<template>
  <ToolWorkspace v-if="tool" :tool="tool">
    <ToolToolbar
      :has-input="!!s.text"
      :has-output="false"
      @clear="clearAll"
      @paste="pasteInput"
      @copy-input="copyText"
      @copy-output="copyText"
      @sample="loadSample"
    />

    <!-- Find & replace -->
    <div class="tool-field">
      <div class="tool-row">
        <input v-model="s.find" class="tool-input tool-input--find" :placeholder="t('tb.replace.find_placeholder')" />
        <input v-model="s.replacement" class="tool-input tool-input--find" :placeholder="t('tb.replace.replace_placeholder')" />
        <button class="tool-act tool-act--primary" @click="doReplace">{{ t("tb.replace.replace_all") }}</button>
      </div>
      <div class="tool-row">
        <label class="tool-checkbox">
          <input v-model="s.caseSensitive" type="checkbox" />
          {{ t("tb.replace.case_sensitive") }}
        </label>
        <label class="tool-checkbox">
          <input v-model="s.useRegex" type="checkbox" />
          {{ t("tb.replace.regex") }}
        </label>
        <span class="tool-badge" :class="{ 'tool-badge--warning': matchCount > 0 }">
          {{ t("tb.replace.matches", { n: matchCount }) }}
        </span>
      </div>
      <div v-if="regexError" class="tool-status tool-status--error">{{ regexError }}</div>
    </div>

    <!-- Line operations -->
    <div class="tool-field">
      <div class="tool-row">
        <span class="tool-row__label">{{ t("tb.replace.line_ops") }}</span>
        <button class="tool-act" @click="applyLineOp('dedupe')">{{ t("tb.replace.op_dedupe") }}</button>
        <button class="tool-act" @click="applyLineOp('sort-asc')">{{ t("tb.replace.op_sort-asc") }}</button>
        <button class="tool-act" @click="applyLineOp('sort-desc')">{{ t("tb.replace.op_sort-desc") }}</button>
        <button class="tool-act" @click="applyLineOp('reverse')">{{ t("tb.replace.op_reverse") }}</button>
        <button class="tool-act" @click="applyLineOp('remove-empty')">{{ t("tb.replace.op_remove-empty") }}</button>
        <label class="tool-checkbox">
          <input v-model="s.ignoreCaseSort" type="checkbox" />
          {{ t("tb.replace.ignore_case") }}
        </label>
        <label class="tool-checkbox">
          <input v-model="s.numericSort" type="checkbox" />
          {{ t("tb.replace.numeric") }}
        </label>
      </div>
    </div>

    <div class="tool-pane">
      <div class="tool-pane__label">{{ t("tb.common.text") }}</div>
      <CodeEditor v-model="s.text" language="text" :min-height="260" :placeholder="t('tb.replace.text_placeholder')" />
    </div>

    <template #footer>
      <span :class="s.statusKind === 'error' ? 'tool-status tool-status--error' : s.statusKind === 'success' ? 'tool-status tool-status--success' : 'tool-status'">
        {{ s.statusText || t("tb.common.ready") }}
      </span>
      <span class="tool-stat">{{ t("tb.common.chars", { n: stats.chars }) }}</span>
      <span class="tool-stat">{{ t("tb.common.lines", { n: stats.lines }) }}</span>
      <span class="tool-stat">{{ t("tb.replace.words", { n: stats.words }) }}</span>
      <span class="tool-stat">{{ t("tb.replace.bytes", { n: stats.bytes }) }}</span>
    </template>
  </ToolWorkspace>
</template>