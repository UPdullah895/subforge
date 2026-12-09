import { defineStore } from "pinia";
import { ref } from "vue";
import { apiInvoke } from "../api/client";

export interface GlossaryEntry {
  source: string;
  target: string;
}

const ENABLED_KEY = "subforge.glossary.enabled";

export const useGlossaryStore = defineStore("glossary", () => {
  const entries = ref<GlossaryEntry[]>([]);
  const path = ref<string | null>(null);
  const storedEnabled =
    typeof localStorage === "undefined" ? "1" : localStorage.getItem(ENABLED_KEY);
  const enabled = ref(storedEnabled !== "0");
  const loading = ref(false);
  const error = ref<string | null>(null);

  function setEnabled(value: boolean): void {
    enabled.value = value;
    try {
      localStorage.setItem(ENABLED_KEY, value ? "1" : "0");
    } catch {
      // localStorage is optional in a sandboxed webview.
    }
  }

  async function load(file: string): Promise<void> {
    loading.value = true;
    error.value = null;
    try {
      entries.value = await apiInvoke<GlossaryEntry[]>("glossary_read", { path: file });
      path.value = file;
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
      throw e;
    } finally {
      loading.value = false;
    }
  }

  async function save(file?: string): Promise<string | null> {
    const target = file ?? path.value;
    if (!target) {
      error.value = "Choose a glossary file first.";
      return null;
    }
    loading.value = true;
    error.value = null;
    try {
      await apiInvoke("glossary_write", { path: target, entries: entries.value });
      path.value = target;
      return target;
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
      return null;
    } finally {
      loading.value = false;
    }
  }

  function addEntry(source = "", target = ""): void {
    entries.value.push({ source, target });
  }

  function removeEntry(index: number): void {
    entries.value.splice(index, 1);
  }

  function apply(text: string): string {
    if (!enabled.value) return text;
    let out = text;
    for (const entry of entries.value) {
      if (entry.source.trim()) out = out.split(entry.source).join(entry.target);
    }
    return out;
  }

  return {
    entries,
    path,
    enabled,
    loading,
    error,
    setEnabled,
    load,
    save,
    addEntry,
    removeEntry,
    apply,
  };
});
