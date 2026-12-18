<script setup lang="ts">
// CodeMirror 6 wrapper: syntax highlighting (json/xml lazy-loaded), line
// numbers, error-line marker, large-text virtualized rendering.
// Purely local — the editor never persists or transmits content.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Compartment, EditorState, StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, placeholder as cmPlaceholder, type DecorationSet } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { oneDark } from "@codemirror/theme-one-dark";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    language?: "json" | "xml" | "text";
    readonly?: boolean;
    placeholder?: string;
    /** 1-based line to highlight as an error, or null to clear. */
    errorLine?: number | null;
    minHeight?: number;
  }>(),
  { language: "text", readonly: false, placeholder: "", errorLine: null, minHeight: 160 }
);

const emit = defineEmits<{
  (e: "update:modelValue", v: string): void;
}>();

const host = ref<HTMLElement | null>(null);
let view: EditorView | null = null;

const setErrorLine = StateEffect.define<number | null>();
const errorLineField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(decos, tr) {
    let next = decos.map(tr.changes);
    for (const effect of tr.effects) {
      if (effect.is(setErrorLine)) {
        if (effect.value === null) {
          next = Decoration.none;
        } else {
          const lineNo = Math.min(Math.max(1, effect.value), tr.state.doc.lines);
          const line = tr.state.doc.line(lineNo);
          next = Decoration.set([Decoration.line({ class: "cm-error-line" }).range(line.from)]);
        }
      }
    }
    return next;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const languageComp = new Compartment();
const readOnlyComp = new Compartment();

async function loadLanguage(lang: string) {
  if (lang === "json") {
    const m = await import("@codemirror/lang-json");
    return m.json();
  }
  if (lang === "xml") {
    const m = await import("@codemirror/lang-xml");
    return m.xml();
  }
  return [];
}

onMounted(async () => {
  const langExt = await loadLanguage(props.language);
  view = new EditorView({
    parent: host.value!,
    state: EditorState.create({
      doc: props.modelValue,
      extensions: [
        basicSetup,
        oneDark,
        errorLineField,
        languageComp.of(langExt),
        readOnlyComp.of(
          props.readonly ? [EditorState.readOnly.of(true), EditorView.editable.of(false)] : []
        ),
        props.placeholder ? cmPlaceholder(props.placeholder) : [],
        EditorView.theme({
          "&": { minHeight: `${props.minHeight}px`, height: "auto" },
          ".cm-scroller": { overflow: "auto" },
        }),
        EditorView.updateListener.of((u) => {
          if (u.docChanged) emit("update:modelValue", u.state.doc.toString());
        }),
      ],
    }),
  });
  if (props.errorLine !== null) applyErrorLine(props.errorLine);
});

function applyErrorLine(line: number | null): void {
  if (!view) return;
  view.dispatch({ effects: setErrorLine.of(line) });
}

watch(
  () => props.modelValue,
  (v) => {
    if (!view) return;
    const current = view.state.doc.toString();
    if (v !== current) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: v } });
    }
  }
);

watch(
  () => props.errorLine,
  (line) => {
    applyErrorLine(line ?? null);
  }
);

watch(
  () => props.language,
  async (lang) => {
    if (!view) return;
    view.dispatch({ effects: languageComp.reconfigure(await loadLanguage(lang)) });
  }
);

watch(
  () => props.readonly,
  (ro) => {
    if (!view) return;
    view.dispatch({
      effects: readOnlyComp.reconfigure(
        ro ? [EditorState.readOnly.of(true), EditorView.editable.of(false)] : []
      ),
    });
  }
);

onBeforeUnmount(() => {
  view?.destroy();
  view = null;
});
</script>

<template>
  <div ref="host" class="code-editor" />
</template>

<style>
.code-editor {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  overflow: hidden;
  background: var(--bg-base);
  min-width: 0;
}
.code-editor .cm-editor {
  height: auto;
  font-size: var(--font-size-sm);
}
.code-editor .cm-editor.cm-focused {
  outline: none;
  border: none;
}
.code-editor .cm-editor.cm-focused .cm-scroller {
  box-shadow: inset 0 0 0 1px var(--border-focus);
}
.code-editor .cm-gutters {
  border-right: 1px solid var(--border-default);
}
.code-editor .cm-error-line {
  background: rgba(244, 135, 113, 0.18);
}
</style>