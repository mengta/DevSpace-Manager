import { ref } from "vue";

// Module-scoped singleton so App.vue (hotkey owner), the palette component
// and any page can share one open/close state.
const paletteOpen = ref(false);

export function useToolPalette() {
  return {
    paletteOpen,
    openPalette: (): void => {
      paletteOpen.value = true;
    },
    closePalette: (): void => {
      paletteOpen.value = false;
    },
  };
}