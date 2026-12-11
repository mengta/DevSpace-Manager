import { invoke } from "@tauri-apps/api/core";
import type { MigrationSuggestion } from "@/types";

export function useOnboarding() {
  return {
    check: () => invoke<boolean>("onboarding_check"),
    complete: () => invoke<void>("onboarding_complete"),
    suggestions: () => invoke<MigrationSuggestion[]>("onboarding_suggestions"),
  };
}