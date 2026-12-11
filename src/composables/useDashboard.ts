import { invoke } from "@tauri-apps/api/core";
import type { DashboardOverview } from "@/types";

export function useDashboard() {
  return {
    overview: () => invoke<DashboardOverview>("dashboard_overview"),
  };
}