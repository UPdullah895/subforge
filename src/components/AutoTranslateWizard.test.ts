import { describe, it, expect, vi, beforeEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { i18n } from "../i18n";
import AutoTranslateWizard from "./AutoTranslateWizard.vue";
import { useAppStore, type AppConfig } from "../stores/appStore";
import { useBatchStore, type VideoFileInfo } from "../stores/batchStore";
import { useBatchJobsStore } from "../stores/batchJobsStore";

vi.mock("../api/client", () => ({ apiInvoke: vi.fn(), isTauri: () => false }));
vi.mock("../api/events", () => ({ apiListen: vi.fn() }));

import { apiInvoke } from "../api/client";
import { apiListen } from "../api/events";

const file: VideoFileInfo = {
  path: "/videos/a.mkv",
  name: "a.mkv",
  tracks: [{ id: 1, track_type: "subtitles", codec: "subrip", properties: { language: "en" } }],
  subtitle_count: 1,
  audio_count: 1,
  video_count: 1,
  external_subs: [],
};

interface SetupOptions {
  ollama?: { available: boolean; models: string[] };
  ollamaError?: string;
  config?: Partial<AppConfig>;
  files?: string[];
}

function setup(options: SetupOptions = {}) {
  const pinia = createPinia();
  setActivePinia(pinia);
  vi.clearAllMocks();
  document.body.innerHTML = "";

  let ollamaCalls = 0;
  const pipelineRequests: Array<Record<string, unknown>> = [];
  vi.mocked(apiListen).mockResolvedValue(() => {});

  const app = useAppStore();
  app.config = {
    theme: "dark",
    language: "en",
    default_engine: "ollama",
    search_online_before_translate: false,
    ...options.config,
  };
  const batch = useBatchStore();
  batch.scannedFiles = [file];

  const ollama = options.ollama ?? {
    available: true,
    models: ["llama3.1:latest", "qwen2.5"],
  };
  vi.mocked(apiInvoke).mockImplementation(
    async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "detect_ollama") {
        ollamaCalls += 1;
        if (options.ollamaError) throw new Error(options.ollamaError);
        return ollama;
      }
      if (cmd === "detect_libretranslate") return { available: false, languages: [] };
      if (cmd === "detect_opencode_cli") return null;
      if (cmd === "run_translation_pipeline") {
        pipelineRequests.push((args as { request: Record<string, unknown> }).request);
        return "pipeline-1";
      }
      return undefined;
    }
  );

  const files = options.files ?? ["/videos/a.mkv"];
  const wrapper = mount(AutoTranslateWizard, {
    props: { open: true, files },
    global: { plugins: [pinia, i18n] },
    attachTo: document.body,
  });
  return {
    wrapper,
    pinia,
    app,
    files,
    getOllamaCalls: () => ollamaCalls,
    pipelineRequests,
  };
}

function buttonByText(text: string): HTMLButtonElement {
  const button = Array.from(document.body.querySelectorAll("button")).find(
    (candidate) => candidate.textContent?.trim() === text
  );
  if (!button) throw new Error(`Button not found: ${text}`);
  return button as HTMLButtonElement;
}

describe("AutoTranslateWizard Ollama model selector", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
  });

  it("lists the detected Ollama models and refreshes on demand", async () => {
    const { wrapper, getOllamaCalls } = setup();
    await flushPromises();

    const select = document.body.querySelector(
      '[data-testid="batch-ollama-model"]'
    ) as HTMLSelectElement;
    expect(select).not.toBeNull();
    expect(Array.from(select.options).map((option) => option.value)).toEqual([
      "llama3.1:latest",
      "qwen2.5",
    ]);
    expect(select.value).toBe("llama3.1:latest");
    expect(getOllamaCalls()).toBe(1);

    const refresh = document.body.querySelector(
      '[data-testid="batch-ollama-refresh"]'
    ) as HTMLButtonElement;
    refresh.click();
    await flushPromises();

    expect(getOllamaCalls()).toBe(2);
    expect(wrapper.emitted("close")).toBeUndefined();
  });

  it("uses the model saved in the config and sends the chosen one to the pipeline", async () => {
    const { wrapper, pipelineRequests } = setup({ config: { ollama_model: "qwen2.5" } });
    await flushPromises();

    const select = document.body.querySelector(
      '[data-testid="batch-ollama-model"]'
    ) as HTMLSelectElement;
    expect(select.value).toBe("qwen2.5");

    select.value = "llama3.1:latest";
    select.dispatchEvent(new Event("change"));
    await wrapper.vm.$nextTick();
    await flushPromises();

    buttonByText(i18n.global.t("autoTranslate.start")).click();
    await flushPromises();
    await flushPromises();

    expect(pipelineRequests).toHaveLength(1);
    expect(pipelineRequests[0].engine).toBe("ollama");
    expect(pipelineRequests[0].model).toBe("llama3.1:latest");
    expect(wrapper.emitted("close")).toBeUndefined();
  });

  it("always lists Ollama, says it is down with the host, and disables Start", async () => {
    const { wrapper } = setup({ ollama: { available: false, models: [] } });
    await flushPromises();

    const providerSelect = document.body.querySelector("select") as HTMLSelectElement;
    const options = Array.from(providerSelect.options);
    expect(options.some((option) => option.value === "ollama")).toBe(true);
    expect(providerSelect.value).toBe("ollama");

    const down = document.body.querySelector('[data-testid="batch-ollama-down"]');
    expect(down).not.toBeNull();
    expect(down!.textContent).toContain("http://localhost:11434");
    expect(down!.textContent).toContain(i18n.global.t("autoTranslate.ollamaDown", {
      host: "http://localhost:11434",
    }));

    const start = buttonByText(i18n.global.t("autoTranslate.start"));
    expect(start.disabled).toBe(true);
    expect(wrapper.emitted("close")).toBeUndefined();
  });

  it("keeps running jobs and their progress when the dialog closes", async () => {
    const { wrapper, pinia, pipelineRequests } = setup();
    await flushPromises();

    buttonByText(i18n.global.t("autoTranslate.start")).click();
    await flushPromises();
    await flushPromises();
    expect(pipelineRequests).toHaveLength(1);

    const store = useBatchJobsStore(pinia);
    expect(store.jobs).toHaveLength(1);
    expect(store.running).toBe(true);

    buttonByText(i18n.global.t("common.close")).click();
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted("close")).toBeTruthy();
    expect(store.jobs).toHaveLength(1);
    expect(store.jobs[0].stage).toBe("extracting");
    expect(store.running).toBe(true);
  });
});
