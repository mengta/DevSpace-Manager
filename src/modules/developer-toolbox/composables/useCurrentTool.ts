import { computed } from "vue";
import { useRoute } from "vue-router";
import { getToolById } from "../registry/toolRegistry";
import type { ToolboxTool } from "../types/toolbox";

/** Resolve the current tool from /toolbox/:toolId. */
export function useCurrentTool() {
  const route = useRoute();
  const tool = computed<ToolboxTool | undefined>(() => getToolById(String(route.params.toolId ?? "")));
  return { tool };
}