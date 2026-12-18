<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "@/i18n";
import ToolWorkspace from "@/modules/developer-toolbox/components/ToolWorkspace.vue";
import ToolToolbar from "@/modules/developer-toolbox/components/ToolToolbar.vue";
import { useCurrentTool } from "@/modules/developer-toolbox/composables/useCurrentTool";
import { useToolContext } from "@/modules/developer-toolbox/composables/useToolContext";
import { copyToClipboard } from "@/modules/developer-toolbox/utils/clipboard";
import {
  commonFormats,
  describeTimestamp,
  formatInTimeZone,
  nowMs,
  parseDateInput,
  parseTimestamp,
  type TimeUnit,
} from "./timestampUtils";

const { t } = useI18n();
const { tool } = useCurrentTool();
const ctx = useToolContext();

interface TimestampSession {
  tsInput: string;
  tsUnit: TimeUnit;
  tzInput: string;
  dateInput: string;
  tsError: string;
  dateError: string;
}

const s = ctx.session<TimestampSession>({
  tsInput: "",
  tsUnit: "auto",
  tzInput: "Asia/Shanghai",
  dateInput: "",
  tsError: "",
  dateError: "",
});

// ---- Timestamp -> date -----------------------------------------------------

const tsResult = computed(() => {
  if (!s.tsInput.trim()) return null;
  const parsed = parseTimestamp(s.tsInput, s.tsUnit);
  if (!parsed.ok || parsed.ms === undefined) return null;
  return describeTimestamp(parsed.ms);
});

const tsMs = computed(() => {
  if (!s.tsInput.trim()) return null;
  const parsed = parseTimestamp(s.tsInput, s.tsUnit);
  return parsed.ok ? (parsed.ms ?? null) : null;
});

const tzResult = computed(() => {
  if (tsMs.value === null) return null;
  return formatInTimeZone(tsMs.value, s.tzInput.trim() || "UTC");
});

const formats = computed(() => {
  if (tsMs.value === null) return [];
  return commonFormats(tsMs.value);
});

function onTsInput(): void {
  s.tsError = "";
  if (!s.tsInput.trim()) return;
  const parsed = parseTimestamp(s.tsInput, s.tsUnit);
  if (!parsed.ok) {
    s.tsError = t("tb.timestamp.errors." + (parsed.error ?? "invalid"));
  } else {
    ctx.record(tool.value?.id ?? "timestamp-converter", "convert", s.tsInput.length);
  }
}

function useNow(): void {
  const ms = nowMs();
  s.tsInput = String(ms);
  s.tsUnit = "auto";
  onTsInput();
}

function switchUnit(unit: TimeUnit): void {
  s.tsUnit = unit;
  onTsInput();
}

// ---- Date -> timestamp -------------------------------------------------------

const dateResult = computed(() => {
  if (!s.dateInput.trim()) return null;
  const parsed = parseDateInput(s.dateInput);
  if (!parsed.ok || parsed.ms === undefined) return null;
  return describeTimestamp(parsed.ms);
});

function onDateInput(): void {
  s.dateError = "";
  if (!s.dateInput.trim()) return;
  const parsed = parseDateInput(s.dateInput);
  if (!parsed.ok) {
    s.dateError = t("tb.timestamp.errors." + (parsed.error ?? "invalid"));
  } else {
    ctx.record(tool.value?.id ?? "timestamp-converter", "convert", s.dateInput.length);
  }
}

function useNowDate(): void {
  s.dateInput = new Date(nowMs()).toISOString();
  onDateInput();
}

function clearAll(): void {
  s.tsInput = "";
  s.tsError = "";
  s.dateInput = "";
  s.dateError = "";
}

const hasInput = computed(() => !!(s.tsInput || s.dateInput));

async function copyText(text: string): Promise<void> {
  if (await copyToClipboard(text)) {
    copyStatus.value = t("tb.common.copied");
    setTimeout(() => (copyStatus.value = ""), 1500);
  }
}
const copyStatus = ref("");

</script>

<template>
  <ToolWorkspace v-if="tool" :tool="tool">
    <ToolToolbar
      :has-input="hasInput"
      :has-output="false"
      @clear="clearAll"
      @paste="() => {}"
      @copy-input="() => {}"
      @copy-output="() => {}"
      @sample="useNow"
    />

    <!-- Timestamp -> date -->
    <div class="tool-field">
      <div class="tool-row" style="margin-bottom: var(--space-2)">
        <span class="tool-row__label">{{ t("tb.timestamp.ts_label") }}</span>
        <button
          v-for="unit in ['auto', 's', 'ms'] as const"
          :key="unit"
          class="tool-act"
          :class="{ 'tool-act--active': s.tsUnit === unit }"
          @click="switchUnit(unit)"
        >
          {{ unit === "auto" ? t("tb.timestamp.unit_auto") : unit === "s" ? t("tb.timestamp.unit_s") : t("tb.timestamp.unit_ms") }}
        </button>
        <button class="tool-act" @click="useNow">{{ t("tb.timestamp.now") }}</button>
      </div>
      <input
        v-model="s.tsInput"
        class="tool-input"
        :placeholder="t('tb.timestamp.ts_placeholder')"
        :class="{ 'tool-input--error': !!s.tsError }"
        @input="onTsInput"
      />
      <div v-if="s.tsError" class="tool-status tool-status--error">{{ s.tsError }}</div>
    </div>

    <div v-if="tsResult && tsResult.ok" class="tool-field">
      <div class="tool-kv">
        <span class="tool-kv__key">{{ t("tb.timestamp.local") }}</span>
        <span class="tool-kv__value">{{ tsResult.local }}</span>
      </div>
      <div class="tool-kv">
        <span class="tool-kv__key">{{ t("tb.timestamp.utc") }}</span>
        <span class="tool-kv__value">{{ tsResult.weekdayUtc }} {{ tsResult.utc }}</span>
      </div>
      <div class="tool-row" style="margin-top: var(--space-2)">
        <span class="tool-row__label">{{ t("tb.timestamp.timezone") }}</span>
        <input v-model="s.tzInput" class="tool-input tool-input--tz" :placeholder="'Asia/Shanghai'" />
        <span class="tool-kv__value" :class="tzResult?.ok ? '' : 'tool-kv__value--danger'">
          {{ tzResult?.ok ? tzResult.value : t("tb.timestamp.errors.invalid-timezone") }}
        </span>
      </div>
    </div>

    <!-- Common formats with one-click copy -->
    <div v-if="formats.length" class="tool-field">
      <div class="tool-pane__label">{{ t("tb.timestamp.formats") }}</div>
      <div class="tool-tree tool-tree--flat">
        <div v-for="f in formats" :key="f.key" class="tool-kv">
          <span class="tool-kv__key">{{ t(`tb.timestamp.fmt_${f.key}`) }}</span>
          <span class="tool-kv__value">{{ f.value }}</span>
          <button class="tool-pane__mode" @click="copyText(f.value)">{{ t("tb.common.copy") }}</button>
        </div>
      </div>
    </div>

    <!-- Date -> timestamp -->
    <div class="tool-field">
      <div class="tool-row" style="margin-bottom: var(--space-2)">
        <span class="tool-row__label">{{ t("tb.timestamp.date_label") }}</span>
        <button class="tool-act" @click="useNowDate">{{ t("tb.timestamp.now") }}</button>
      </div>
      <input
        v-model="s.dateInput"
        class="tool-input"
        :placeholder="t('tb.timestamp.date_placeholder')"
        :class="{ 'tool-input--error': !!s.dateError }"
        @input="onDateInput"
      />
      <div v-if="s.dateError" class="tool-status tool-status--error">{{ s.dateError }}</div>
    </div>

    <div v-if="dateResult && dateResult.ok" class="tool-field">
      <div class="tool-kv">
        <span class="tool-kv__key">{{ t("tb.timestamp.unit_s") }}</span>
        <span class="tool-kv__value">{{ dateResult.seconds }}</span>
      </div>
      <div class="tool-kv">
        <span class="tool-kv__key">{{ t("tb.timestamp.unit_ms") }}</span>
        <span class="tool-kv__value">{{ dateResult.milliseconds }}</span>
      </div>
      <div class="tool-kv">
        <span class="tool-kv__key">ISO 8601</span>
        <span class="tool-kv__value">{{ dateResult.iso }}</span>
        <button class="tool-pane__mode" @click="copyText(dateResult.iso || '')">{{ t("tb.common.copy") }}</button>
      </div>
    </div>

    <template #footer>
      <span class="tool-status tool-status--success">{{ copyStatus || t("tb.common.ready") }}</span>
    </template>
  </ToolWorkspace>
</template>