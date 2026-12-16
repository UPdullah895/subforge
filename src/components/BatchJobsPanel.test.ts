import { describe, it, expect, vi, beforeEach } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { i18n } from "../i18n";
import BatchJobsPanel from "./BatchJobsPanel.vue";
import { useBatchJobsStore, type BatchJob } from "../stores/batchJobsStore";
import { useAppStore } from "../stores/appStore";

vi.mock("../api/client", () => ({ apiInvoke: vi.fn(), isTauri: () => false }));
vi.mock("../api/events", () => ({ apiListen: vi.fn() }));

const baseParams = {
  provider: "ollama" as const,
  sourceLang: "en",
  targetLang: "ar",
  autoMerge: true,
  deleteOriginal: false,
  setDefaultSubtitle: false,
};

function job(overrides: Partial<BatchJob> = {}): BatchJob {
  return {
    id: "job-1",
    path: "/videos/a.mkv",
    name: "a.mkv → AR",
    lang: "ar",
    stage: "translating",
    progress: 40,
    paused: false,
    params: { ...baseParams },
    ...overrides,
  };
}

function setup(jobs: BatchJob[] = [], panelOpen = true) {
  const pinia = createPinia();
  setActivePinia(pinia);
  const store = useBatchJobsStore();
  store.jobs = jobs;
  store.setPanelOpen(panelOpen);
  const wrapper = mount(BatchJobsPanel, { global: { plugins: [pinia, i18n] } });
  return { wrapper, store, pinia };
}

describe("BatchJobsPanel", () => {
  beforeEach(() => vi.clearAllMocks());

  it("renders nothing when there are no jobs and the panel is closed", () => {
    const { wrapper } = setup([], false);
    expect(wrapper.find('[data-testid="batch-jobs-panel"]').exists()).toBe(false);
  });

  it("shows the empty message when opened with no jobs", () => {
    const { wrapper } = setup([], true);
    expect(wrapper.get('[data-testid="batch-jobs-panel"]').text()).toContain(
      i18n.global.t("batchJobs.none")
    );
  });

  it("renders jobs, overall progress and calls the store actions", async () => {
    const active = job({ id: "active", jobId: "backend-1", progress: 40 });
    const failed = job({
      id: "failed",
      name: "b.mkv → AR",
      stage: "error",
      progress: 60,
      message: "engine failed",
      needsTranscription: true,
    });
    const { wrapper, store } = setup([active, failed]);
    const togglePause = vi.spyOn(store, "togglePause").mockResolvedValue();
    const cancel = vi.spyOn(store, "cancel").mockResolvedValue();
    const retry = vi.spyOn(store, "retry").mockResolvedValue();
    const cancelAll = vi.spyOn(store, "cancelAll").mockResolvedValue();
    const clearFinished = vi.spyOn(store, "clearFinished").mockReturnValue();

    const panel = wrapper.get('[data-testid="batch-jobs-panel"]');
    expect(panel.text()).toContain("a.mkv → AR");
    expect(panel.text()).toContain(i18n.global.t("autoTranslate.stage.translating"));
    expect(panel.text()).toContain("50%");
    expect(panel.text()).toContain("engine failed");

    expect(panel.find('[data-testid="batch-job-cancel-failed"]').exists()).toBe(false);
    expect(panel.find('[data-testid="batch-job-pause-failed"]').exists()).toBe(false);
    expect(panel.find('[data-testid="batch-job-retry-failed"]').exists()).toBe(true);

    await wrapper.get('[data-testid="batch-job-pause-active"]').trigger("click");
    expect(togglePause).toHaveBeenCalledWith("active");
    await wrapper.get('[data-testid="batch-job-cancel-active"]').trigger("click");
    expect(cancel).toHaveBeenCalledWith("active");
    await wrapper.get('[data-testid="batch-job-retry-failed"]').trigger("click");
    expect(retry).toHaveBeenCalledWith("failed");
    await wrapper.get('[data-testid="batch-jobs-cancel-all"]').trigger("click");
    expect(cancelAll).toHaveBeenCalled();
    await wrapper.get('[data-testid="batch-jobs-clear-finished"]').trigger("click");
    expect(clearFinished).toHaveBeenCalled();
  });

  it("sends a subtitle-less job to Speech to Text and closes the panel", async () => {
    const { wrapper, store, pinia } = setup([
      job({ id: "no-sub", stage: "error", needsTranscription: true }),
    ]);
    const app = useAppStore(pinia);
    const open = vi.spyOn(app, "openInTranscribe");

    await wrapper.get('[data-testid="batch-job-transcribe"]').trigger("click");

    expect(open).toHaveBeenCalledWith("/videos/a.mkv");
    expect(store.panelOpen).toBe(false);
  });
});
