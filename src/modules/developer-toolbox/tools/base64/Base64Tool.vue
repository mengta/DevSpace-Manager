<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeEditor from "@/modules/developer-toolbox/components/CodeEditor.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { downloadBytesFile, downloadTextFile, formatFileSize } from "@/modules/developer-toolbox/utils/download";
import { decodeBase64, decodeBase64Bytes, encodeBase64, encodeBytesBase64 } from "./base64Utils";
import { isImageMime, parseDataUri, sniffImageMime } from "./dataUri";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

interface Base64Session {
  input: string;
  output: string;
  urlSafe: boolean;
  wrapDataUri: boolean;
  statusText: string;
  statusKind: "none" | "error" | "success";
  fileName: string;
  fileSize: number;
}

const s = ctx.session<Base64Session>({
  input: "",
  output: "",
  urlSafe: false,
  wrapDataUri: false,
  statusText: "",
  statusKind: "none",
  fileName: "",
  fileSize: 0,
});

const SAMPLE = "DevSpace Manager 开发者工具箱 — 本地处理，不上传数据。";
const MAX_FILE_SIZE = 100 * 1024 * 1024;

// ---- Image preview (blob URL is component-local, never persisted) ---------
const previewMime = ref<string | null>(null);
let previewUrl = "";

function setPreview(bytes: Uint8Array, mime?: string): void {
  clearPreview();
  const sniffed = mime ?? sniffImageMime(bytes);
  if (!sniffed || !isImageMime(sniffed)) return;
  previewMime.value = sniffed;
  const blob = new Blob([bytes.slice().buffer as ArrayBuffer], { type: sniffed });
  previewUrl = URL.createObjectURL(blob);
}

function clearPreview(): void {
  if (previewUrl) URL.revokeObjectURL(previewUrl);
  previewUrl = "";
  previewMime.value = null;
}

onBeforeUnmount(clearPreview);

watch(
  () => s.output,
  (v) => {
    if (!v) clearPreview();
  }
);

function clearStatus(): void {
  s.statusText = "";
  s.statusKind = "none";
}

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

const hasFile = computed(() => !!s.fileName);
const hasInput = computed(() => !!s.input || hasFile.value);

// ---- Text encode / decode --------------------------------------------------

function runEncode(): void {
  clearStatus();
  s.output = "";
  clearPreview();
  if (!s.input) {
    fail(t("tb.err.empty_input"));
    return;
  }
  const result = encodeBase64(s.input, s.urlSafe);
  if (!result.ok) {
    fail(t("tb.base64.invalid"));
    return;
  }
  s.output = s.wrapDataUri ? `data:text/plain;charset=utf-8;base64,${result.output}` : result.output;
  ok();
  ctx.record(tool.value?.id ?? "base64", "encode", s.input.length);
}

function runDecode(): void {
  clearStatus();
  s.output = "";
  clearPreview();
  if (!s.input.trim()) {
    fail(t("tb.err.empty_input"));
    return;
  }
  // Data URI pasted whole? Report and strip before decoding.
  const uri = parseDataUri(s.input);
  if (uri.ok && uri.base64 !== undefined) {
    s.input = uri.base64;
    ok(t("tb.base64.data_uri_detected", { mime: uri.mime ?? "" }));
  }
  const textResult = decodeBase64(s.input);
  if (textResult.ok) {
    s.output = textResult.output;
    ok();
    ctx.record(tool.value?.id ?? "base64", "decode", s.input.length);
    return;
  }
  // Not valid UTF-8 text — try raw bytes (binary payload, e.g. an image).
  const bytesResult = decodeBase64Bytes(s.input);
  if (!bytesResult.ok) {
    fail(t("tb.base64.invalid"));
    return;
  }
  setPreview(bytesResult.bytes!);
  ok(t("tb.base64.binary_detected"));
  ctx.record(tool.value?.id ?? "base64", "decode", s.input.length);
}

// ---- File mode ---------------------------------------------------------------

const fileInput = ref<HTMLInputElement | null>(null);

function pickFile(): void {
  fileInput.value?.click();
}

function onFileChange(e: Event): void {
  const file = (e.target as HTMLInputElement).files?.[0];
  (e.target as HTMLInputElement).value = "";
  clearStatus();
  if (!file) return;
  if (file.size > MAX_FILE_SIZE) {
    fail(t("tb.base64.file_too_large", { max: "100 MB" }));
    return;
  }
  const reader = new FileReader();
  reader.onload = () => {
    try {
      const bytes = new Uint8Array(reader.result as ArrayBuffer);
      s.fileName = file.name;
      s.fileSize = file.size;
      s.input = "";
      const result = encodeBytesBase64(bytes, s.urlSafe);
      if (result.ok) {
        s.output = result.output;
        setPreview(bytes, file.type || undefined);
        ok(t("tb.base64.file_encoded", { name: file.name }));
        ctx.record(tool.value?.id ?? "base64", "file-encode", file.size);
      } else {
        fail(t("tb.base64.invalid"));
      }
    } catch {
      fail(t("tb.base64.file_read_failed"));
    }
  };
  reader.onerror = () => fail(t("tb.base64.file_read_failed"));
  reader.readAsArrayBuffer(file);
}

function removeFile(): void {
  s.fileName = "";
  s.fileSize = 0;
  s.output = "";
  clearPreview();
}

// ---- Exports ------------------------------------------------------------------

function exportTxt(): void {
  if (!s.output) return;
  if (downloadTextFile(s.output, s.fileName ? `${s.fileName}.base64.txt` : "base64-result.txt")) {
    ok(t("tb.base64.export_started", { name: "base64.txt" }));
  } else {
    fail(t("tb.base64.export_failed"));
  }
}

function downloadDecodedFile(): void {
  if (!s.input.trim()) return;
  const bytesResult = decodeBase64Bytes(s.input);
  if (!bytesResult.ok) {
    fail(t("tb.base64.invalid"));
    return;
  }
  const bytes = bytesResult.bytes!;
  const mime = sniffImageMime(bytes) ?? "application/octet-stream";
  const ext = mime.split("/")[1]?.replace("svg+xml", "svg") ?? "bin";
  if (downloadBytesFile(bytes, s.fileName || `decoded.${ext}`, mime)) {
    ok(t("tb.base64.download_started"));
  } else {
    fail(t("tb.base64.export_failed"));
  }
}

function loadSample(): void {
  s.input = SAMPLE;
  s.fileName = "";
  s.fileSize = 0;
  s.output = "";
  clearPreview();
  clearStatus();
}

function clearAll(): void {
  s.input = "";
  s.output = "";
  s.fileName = "";
  s.fileSize = 0;
  clearPreview();
  clearStatus();
}

async function pasteInput(): Promise<void> {
  const text = await pasteFromClipboard();
  if (text !== null) {
    s.input = text;
    s.fileName = "";
  } else {
    fail(t("tb.err.clipboard_read_failed"));
  }
}

async function copyInput(): Promise<void> {
  if (await copyToClipboard(s.input)) ok(t("tb.common.copied"));
}

async function copyOutput(): Promise<void> {
  if (await copyToClipboard(s.output)) ok(t("tb.common.copied"));
}
</script>

<template>
  <ToolWorkspace v-if="tool" :tool="tool">
    <ToolToolbar
      :has-input="hasInput"
      :has-output="!!s.output"
      swapable
      @clear="clearAll"
      @paste="pasteInput"
      @copy-input="copyInput"
      @copy-output="copyOutput"
      @sample="loadSample"
      @swap="() => {}"
    />

    <div class="tool-actions">
      <button class="tool-act tool-act--primary" @click="pickFile">{{ t("tb.base64.select_file") }}</button>
      <button class="tool-act tool-act--primary" :disabled="!s.input" @click="runEncode">{{ t("tb.base64.encode") }}</button>
      <button class="tool-act" :disabled="!s.input" @click="runDecode">{{ t("tb.base64.decode") }}</button>
      <button class="tool-act" :disabled="!s.input" @click="downloadDecodedFile">{{ t("tb.base64.download_file") }}</button>
      <label class="tool-checkbox">
        <input v-model="s.urlSafe" type="checkbox" />
        {{ t("tb.base64.url_safe") }}
      </label>
      <label class="tool-checkbox">
        <input v-model="s.wrapDataUri" type="checkbox" />
        {{ t("tb.base64.wrap_data_uri") }}
      </label>
      <input ref="fileInput" type="file" class="base64-file-input" @change="onFileChange" />
    </div>

    <div v-if="hasFile" class="tool-row base64-file-row">
      <span class="tool-badge tool-badge--success">{{ t("tb.base64.file_label") }}</span>
      <span class="base64-file-row__name" :title="s.fileName">{{ s.fileName }}</span>
      <span class="tool-stat">{{ formatFileSize(s.fileSize) }}</span>
      <button class="tool-pane__mode" @click="removeFile">{{ t("tb.base64.remove_file") }}</button>
    </div>

    <div class="tool-panes">
      <div class="tool-pane">
        <div class="tool-pane__label">
          {{ t("tb.common.input") }}
          <span class="tool-stat">{{ t("tb.base64.data_uri_hint") }}</span>
        </div>
        <CodeEditor v-model="s.input" language="text" :min-height="200" :placeholder="t('tb.base64.input_placeholder')" />
      </div>
      <div class="tool-pane">
        <div class="tool-pane__label">
          {{ t("tb.common.output") }}
          <button class="tool-pane__mode" :disabled="!s.output" @click="exportTxt">{{ t("tb.base64.export_txt") }}</button>
        </div>
        <CodeEditor v-model="s.output" language="text" readonly :min-height="200" />
        <img v-if="previewUrl" :src="previewUrl" class="base64-preview" :alt="previewMime ?? 'preview'" />
      </div>
    </div>

    <template #footer>
      <span :class="s.statusKind === 'error' ? 'tool-status tool-status--error' : s.statusKind === 'success' ? 'tool-status tool-status--success' : 'tool-status'">
        {{ s.statusText || t("tb.common.ready") }}
      </span>
      <span v-if="!hasFile" class="tool-stat">{{ t("tb.common.chars", { n: s.input.length }) }}</span>
      <span v-if="s.output" class="tool-stat">{{ t("tb.common.chars", { n: s.output.length }) }}</span>
    </template>
  </ToolWorkspace>
</template>

<style scoped>
.base64-file-input {
  display: none;
}
.base64-file-row__name {
  max-width: 420px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}
.base64-preview {
  margin-top: var(--space-2);
  max-width: 100%;
  max-height: 260px;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
}
</style>