<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import CodeInput from "@/modules/developer-toolbox/components/CodeInput.vue";
import CodeEditor from "@/modules/developer-toolbox/components/CodeEditor.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard, pasteFromClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import { buildJwt, extractTimeField, parseJwt } from "./jwtUtils";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

// Token contents stay in memory only: never saved to localStorage or logs.
interface JwtSession {
  token: string;
  mode: "parse" | "edit";
  headerJson: string;
  payloadJson: string;
  builtToken: string;
  statusText: string;
  statusKind: "none" | "error" | "success";
}

const s = ctx.session<JwtSession>({
  token: "",
  mode: "parse",
  headerJson: "",
  payloadJson: "",
  builtToken: "",
  statusText: "",
  statusKind: "none",
});

const SAMPLE_TOKEN =
  "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkRldlNwYWNlIOeUqOaItyIsImlzcyI6ImRldnNwYWNlIiwiZXhwIjoxOTAwMDAwMDAwLCJpYXQiOjE2MDAwMDAwMDAsIm5iZiI6MTU5OTk5OTkwMH0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";

const parsed = computed(() => (s.token.trim() ? parseJwt(s.token) : null));
const result = parsed;

function report(kind: "error" | "success", text: string): void {
  s.statusText = text;
  s.statusKind = kind;
}

function ok(text = t("tb.common.done")): void {
  report("success", text);
}

const parseError = computed(() => {
  if (!result.value) return "";
  if (result.value.ok) return "";
  const key = result.value.error === "empty" ? "tb.err.empty_input" : "tb.jwt.invalid";
  return t(key);
});

const expField = computed(() => (result.value?.payload ? extractTimeField(result.value.payload, "exp") : null));
const iatField = computed(() => (result.value?.payload ? extractTimeField(result.value.payload, "iat") : null));
const nbfField = computed(() => (result.value?.payload ? extractTimeField(result.value.payload, "nbf") : null));

function fmtDate(d: Date | null | undefined): string {
  if (!d) return "—";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

const otherClaims = computed(() => {
  const payload = result.value?.payload;
  if (!payload) return [];
  const reserved = new Set(["exp", "iat", "nbf", "iss", "sub", "aud"]);
  return Object.entries(payload).filter(([k]) => !reserved.has(k));
});

function fmtValue(v: unknown): string {
  if (typeof v === "string") return v;
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}

// ---- Payload editing ---------------------------------------------------------

function startEdit(): void {
  const p = result.value;
  if (!p?.ok) return;
  s.headerJson = JSON.stringify(p.header, null, 2);
  s.payloadJson = JSON.stringify(p.payload, null, 2);
  s.builtToken = "";
  s.mode = "edit";
  s.statusText = "";
  s.statusKind = "none";
}

function backToParse(): void {
  s.mode = "parse";
  s.statusText = "";
  s.statusKind = "none";
}

function rebuildToken(): void {
  const p = result.value;
  const signature = p?.ok ? (p.signatureRaw ?? "") : "";
  const built = buildJwt(s.headerJson, s.payloadJson, signature);
  if (!built.ok) {
    report("error", t(`tb.jwt.${built.error}`));
    return;
  }
  s.builtToken = built.ok ? (built.token ?? "") : s.builtToken;
  ok(t("tb.jwt.rebuilt_note"));
  ctx.record(tool.value?.id ?? "jwt-parser", "edit-payload", s.payloadJson.length);
}

async function copyBuilt(): Promise<void> {
  if (await copyToClipboard(s.builtToken)) ok(t("tb.common.copied"));
}

function loadSample(): void {
  s.token = SAMPLE_TOKEN;
  s.mode = "parse";
  s.statusText = "";
  s.statusKind = "none";
}

function clearAll(): void {
  s.token = "";
  s.mode = "parse";
  s.headerJson = "";
  s.payloadJson = "";
  s.builtToken = "";
  s.statusText = "";
  s.statusKind = "none";
}

async function pasteInput(): Promise<void> {
  const text = await pasteFromClipboard();
  if (text !== null) s.token = text;
  else report("error", t("tb.err.clipboard_read_failed"));
}

function copyToken(): void {
  ok(t("tb.jwt.copy_hint"));
}
</script>

<template>
  <ToolWorkspace v-if="tool" :tool="tool">
    <div class="tool-note">{{ t("tb.jwt.decode_only_note") }}</div>

    <ToolToolbar
      :has-input="!!s.token"
      :has-output="false"
      @clear="clearAll"
      @paste="pasteInput"
      @copy-input="copyToken"
      @copy-output="copyToken"
      @sample="loadSample"
    />

    <div class="tool-field">
      <label class="tool-field__label">{{ t("tb.jwt.token_label") }}</label>
      <CodeInput v-model="s.token" :min-height="90" :placeholder="t('tb.jwt.token_placeholder')" :error="!!parseError" />
    </div>

    <div v-if="parseError" class="tool-status tool-status--error">{{ parseError }}</div>

    <template v-else-if="result && result.ok && s.mode === 'parse'">
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="startEdit">{{ t("tb.jwt.edit_payload") }}</button>
      </div>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">HEADER</div>
          <div class="tool-tree">
            <div v-for="(v, k) in result.header" :key="k" class="tool-kv">
              <span class="tool-kv__key">{{ k }}</span>
              <span class="tool-kv__value">{{ fmtValue(v) }}</span>
            </div>
          </div>
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">PAYLOAD</div>
          <div class="tool-tree">
            <div v-if="result.payload?.iss" class="tool-kv">
              <span class="tool-kv__key">iss</span>
              <span class="tool-kv__value">{{ result.payload.iss }}</span>
            </div>
            <div v-if="result.payload?.sub !== undefined" class="tool-kv">
              <span class="tool-kv__key">sub</span>
              <span class="tool-kv__value">{{ fmtValue(result.payload.sub) }}</span>
            </div>
            <div v-if="result.payload?.aud !== undefined" class="tool-kv">
              <span class="tool-kv__key">aud</span>
              <span class="tool-kv__value">{{ fmtValue(result.payload.aud) }}</span>
            </div>
            <div class="tool-kv">
              <span class="tool-kv__key">iat</span>
              <span class="tool-kv__value">{{ fmtDate(iatField?.date) }}</span>
            </div>
            <div class="tool-kv">
              <span class="tool-kv__key">nbf</span>
              <span class="tool-kv__value">{{ fmtDate(nbfField?.date) }}</span>
            </div>
            <div class="tool-kv">
              <span class="tool-kv__key">exp</span>
              <span class="tool-kv__value" :class="expField?.expired ? 'tool-kv__value--danger' : 'tool-kv__value--success'">
                {{ fmtDate(expField?.date) }}
              </span>
              <span v-if="expField?.expired !== null && expField?.expired !== undefined" class="tool-badge" :class="expField.expired ? 'tool-badge--danger' : 'tool-badge--success'">
                {{ expField.expired ? t("tb.jwt.expired") : t("tb.jwt.active") }}
              </span>
            </div>
            <div v-for="[k, v] in otherClaims" :key="k" class="tool-kv">
              <span class="tool-kv__key">{{ k }}</span>
              <span class="tool-kv__value">{{ fmtValue(v) }}</span>
            </div>
          </div>
        </div>
      </div>
      <div class="tool-kv">
        <span class="tool-kv__key">SIGNATURE</span>
        <span class="tool-kv__value">{{ result.signatureRaw }}</span>
      </div>
    </template>

    <!-- Payload editing mode -->
    <template v-else-if="s.mode === 'edit'">
      <div class="tool-actions">
        <button class="tool-act tool-act--primary" @click="rebuildToken">{{ t("tb.jwt.rebuild") }}</button>
        <button class="tool-act" @click="backToParse">{{ t("tb.jwt.back_to_parse") }}</button>
      </div>
      <div class="tool-panes">
        <div class="tool-pane">
          <div class="tool-pane__label">HEADER (JSON)</div>
          <CodeEditor v-model="s.headerJson" language="json" :min-height="130" />
        </div>
        <div class="tool-pane">
          <div class="tool-pane__label">PAYLOAD (JSON)</div>
          <CodeEditor v-model="s.payloadJson" language="json" :min-height="130" />
        </div>
      </div>
      <div v-if="s.builtToken" class="tool-field">
        <div class="tool-note">{{ t("tb.jwt.rebuilt_note") }}</div>
        <div class="tool-row">
          <input class="tool-input" :value="s.builtToken" readonly spellcheck="false" />
          <button class="tool-act" @click="copyBuilt">{{ t("tb.common.copy") }}</button>
        </div>
      </div>
    </template>

    <template #footer>
      <span :class="s.statusKind === 'error' ? 'tool-status tool-status--error' : s.statusKind === 'success' ? 'tool-status tool-status--success' : 'tool-status'">
        {{ s.statusText || parseError || t("tb.common.ready") }}
      </span>
      <span class="tool-stat">{{ t("tb.common.chars", { n: s.token.length }) }}</span>
    </template>
  </ToolWorkspace>
</template>