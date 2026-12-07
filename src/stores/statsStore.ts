import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { apiInvoke, isTauri } from "../api/client";

export interface RecentJob {
  id: string;
  file: string;
  status: "completed" | "failed" | "cancelled" | string;
  engine: string;
  words: number;
  at: number;
  output?: string | null;
}

export interface DailyStats {
  words: number;
  tokens: number;
}

export interface HomeStats {
  version: number;
  since: string;
  words: number;
  tokens_exact_input: number;
  tokens_exact_output: number;
  tokens_estimated_input: number;
  tokens_estimated_output: number;
  jobs_completed: number;
  jobs_failed: number;
  jobs_cancelled: number;
  recent: RecentJob[];
  daily: Record<string, DailyStats>;
}

const EMPTY: HomeStats = {
  version: 1,
  since: "",
  words: 0,
  tokens_exact_input: 0,
  tokens_exact_output: 0,
  tokens_estimated_input: 0,
  tokens_estimated_output: 0,
  jobs_completed: 0,
  jobs_failed: 0,
  jobs_cancelled: 0,
  recent: [],
  daily: {},
};

function normalize(value: Partial<HomeStats> | null | undefined): HomeStats {
  if (!value) return { ...EMPTY, recent: [], daily: {} };
  return {
    ...EMPTY,
    ...value,
    recent: Array.isArray(value.recent) ? value.recent : [],
    daily: value.daily && typeof value.daily === "object" ? value.daily : {},
  };
}

export const useStatsStore = defineStore("stats", () => {
  const stats = ref<HomeStats>({ ...EMPTY, recent: [], daily: {} });
  const loading = ref(false);
  const error = ref<string | null>(null);

  const exactTokens = computed(
    () => stats.value.tokens_exact_input + stats.value.tokens_exact_output
  );
  const estimatedTokens = computed(
    () => stats.value.tokens_estimated_input + stats.value.tokens_estimated_output
  );
  const totalTokens = computed(() => exactTokens.value + estimatedTokens.value);
  const hasEstimated = computed(() => estimatedTokens.value > 0);
  const successRate = computed(() => {
    const total = stats.value.jobs_completed + stats.value.jobs_failed;
    if (total < 5) return null;
    return Math.round((stats.value.jobs_completed / total) * 100);
  });

  async function load(): Promise<void> {
    if (!isTauri()) return;
    loading.value = true;
    error.value = null;
    try {
      stats.value = normalize(await apiInvoke<HomeStats>("home_stats"));
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      loading.value = false;
    }
  }

  async function reset(): Promise<void> {
    if (!isTauri()) return;
    try {
      stats.value = normalize(await apiInvoke<HomeStats>("reset_home_stats"));
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
    }
  }

  return {
    stats,
    loading,
    error,
    exactTokens,
    estimatedTokens,
    totalTokens,
    hasEstimated,
    successRate,
    load,
    reset,
  };
});
