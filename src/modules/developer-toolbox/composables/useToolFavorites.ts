import { ref } from "vue";
import { loadFavorites, saveFavorites } from "../utils/storage";

// Module-scoped singleton so the home page, detail page and every tool
// component share the same favorites state (backed by localStorage).
const favorites = ref<string[]>(loadFavorites());

export function useToolFavorites() {
  function isFavorited(id: string): boolean {
    return favorites.value.includes(id);
  }

  function toggleFavorite(id: string): void {
    if (favorites.value.includes(id)) {
      favorites.value = favorites.value.filter((f) => f !== id);
    } else {
      favorites.value = [...favorites.value, id];
    }
    saveFavorites(favorites.value);
  }

  return { favorites, isFavorited, toggleFavorite };
}