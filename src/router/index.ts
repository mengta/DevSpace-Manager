import { createRouter, createWebHashHistory, type RouteRecordRaw } from "vue-router";

const routes: RouteRecordRaw[] = [
  { path: "/", redirect: "/dashboard" },
  { path: "/onboarding", name: "onboarding", component: () => import("@/views/onboarding/OnboardingPage.vue") },
  { path: "/dashboard", name: "dashboard", component: () => import("@/views/dashboard/DashboardPage.vue") },
  { path: "/scan", name: "scan", component: () => import("@/views/scan/ScanPage.vue") },
  { path: "/migrate", name: "migrate", component: () => import("@/views/migrate/MigratePage.vue") },
  { path: "/environments", name: "environments", component: () => import("@/views/environments/EnvironmentsPage.vue") },
  { path: "/tasks", name: "tasks", component: () => import("@/views/tasks/TasksPage.vue") },

  { path: "/settings", name: "settings", component: () => import("@/views/settings/SettingsPage.vue") },
];

const router = createRouter({
  history: createWebHashHistory(),
  routes,
});

export default router;