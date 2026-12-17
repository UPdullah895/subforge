import { describe, it, expect, vi, beforeEach } from "vitest";
import { setActivePinia, createPinia } from "pinia";
import { useBatchJobsStore, type BatchJob } from "./batchJobsStore";
import { useBatchStore, type VideoFileInfo } from "./batchStore";
import { useAppStore } from "./appStore";
import { useTranslateStore } from "./translateStore";

vi.mock("../api/client", () => ({ apiInvoke: vi.fn() }));
vi.mock("../api/events", () => ({ apiListen: vi.fn() }));

import { apiInvoke } from "../api/client";
import { apiListen } from "../api/events";

let handlers: Record<string, Array<(payload: unknown) => void>>;
let pipelineCounter = 0;

function emit(event: string, payload: unknown) {
  for (const handler of handlers[event] ?? []) handler(payload);
}

function videoFile(path: string, withSubtitle = true): VideoFileInfo {
  return {
    path,
    name: path.split("/").pop() ?? path,
    tracks: withSubtitle
      ? [{ id: 1, track_type: "subtitles", codec: "subrip", properties: { language: "en" } }]
      : [],
    subtitle_count: withSubtitle ? 1 : 0,
    audio_count: 1,
    video_count: 1,
    external_subs: [],
  };
}

function setup(withSubtitle = true) {
  const app = useAppStore();
  app.config = { theme: "dark", language: "en", search_online_before_translate: false };
  const batch = useBatchStore();
  batch.scannedFiles = [videoFile("/videos/a.mkv", withSubtitle)];
  return { store: useBatchJobsStore(), batch };
}

const startParams = {
  provider: "ollama" as const,
  sourceLang: "en",
  targetLangs: ["ar"],
  autoMerge: true,
  deleteOriginal: false,
  setDefaultSubtitle: false,
};

describe("batchJobsStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    handlers = {};
    pipelineCounter = 0;
    vi.mocked(apiListen).mockImplementation(async (event, handler) => {
      (handlers[event] ??= []).push(handler as (payload: unknown) => void);
      return () => {};
    });
    vi.mocked(apiInvoke).mockImplementation(async (cmd: string) => {
      if (cmd === "run_translation_pipeline") {
        pipelineCounter += 1;
        return `pipeline-${pipelineCounter}`;
      }
      return undefined;
    });
  });

  it("registers job listeners once and updates progress and completion", async () => {
    const { store } = setup();
    await store.start(startParams, ["/videos/a.mkv"]);

    expect(store.jobs).toHaveLength(1);
    const job = store.jobs[0];
    expect(job.jobId).toBe("pipeline-1");
    expect(job.stage).toBe("extracting");
    expect(store.running).toBe(true);

    const registrations = vi.mocked(apiListen).mock.calls.length;
    emit("job-progress", {
      job_id: "pipeline-1",
      stage: "translating",
      progress: 40,
      message: "Working",
    });
    expect(job.stage).toBe("translating");
    expect(job.progress).toBe(40);
    expect(job.message).toBe("Working");
    expect(store.overallProgress).toBe(40);

    emit("job-completed", { job_id: "pipeline-1", status: "completed" });
    expect(job.stage).toBe("done");
    expect(job.progress).toBe(100);
    expect(store.running).toBe(false);
    expect(store.overallProgress).toBe(100);

    await store.start(startParams, ["/videos/a.mkv"]);
    expect(vi.mocked(apiListen).mock.calls.length).toBe(registrations);
  });

  it("sends the selected ollama model in the pipeline request", async () => {
    const { store } = setup();
    const translate = useTranslateStore();
    translate.selectedOllamaModel = "qwen2.5";

    await store.start(startParams, ["/videos/a.mkv"]);

    const call = vi
      .mocked(apiInvoke)
      .mock.calls.find((entry) => entry[0] === "run_translation_pipeline");
    expect(call).toBeTruthy();
    const request = (call![1] as { request: Record<string, unknown> }).request;
    expect(request).toEqual({
      video_path: "/videos/a.mkv",
      track_id: 1,
      engine: "ollama",
      source_lang: "en",
      target_lang: "ar",
      auto_merge: true,
      set_default_subtitle: false,
      delete_original_after_merge: false,
      host: "http://localhost:11434",
      model: "qwen2.5",
    });
  });

  it("retries a failed job with its stored params", async () => {
    let attempts = 0;
    vi.mocked(apiInvoke).mockImplementation(async (cmd: string) => {
      if (cmd === "run_translation_pipeline") {
        attempts += 1;
        if (attempts === 1) throw new Error("engine boom");
        return "pipeline-retry";
      }
      return undefined;
    });
    const { store } = setup();
    await store.start(startParams, ["/videos/a.mkv"]);
    const job = store.jobs[0];
    expect(job.stage).toBe("error");
    expect(job.message).toBe("engine boom");
    expect(store.running).toBe(false);

    await store.retry(job.id);

    expect(job.jobId).toBe("pipeline-retry");
    expect(job.stage).toBe("extracting");
    expect(job.message).toBeUndefined();
    expect(job.params).toMatchObject({
      provider: "ollama",
      sourceLang: "en",
      targetLang: "ar",
      autoMerge: true,
      deleteOriginal: false,
      setDefaultSubtitle: false,
    });
    expect(attempts).toBe(2);
  });

  it("keeps needsTranscription when retrying a file without subtitle tracks", async () => {
    const { store } = setup(false);
    await store.start(startParams, ["/videos/a.mkv"]);
    const job = store.jobs[0];
    expect(job.stage).toBe("error");
    expect(job.needsTranscription).toBe(true);

    await store.retry(job.id);
    expect(job.stage).toBe("error");
    expect(job.needsTranscription).toBe(true);
  });

  it("cancels started jobs only, and toggles pause through the job queue", async () => {
    const { store } = setup();
    await store.start(startParams, ["/videos/a.mkv"]);
    const job = store.jobs[0];

    const unstarted: BatchJob = {
      id: "not-started",
      path: "/videos/b.mkv",
      name: "b.mkv → AR",
      lang: "ar",
      stage: "queued",
      progress: 0,
      paused: false,
      params: {
        provider: "ollama",
        sourceLang: "en",
        targetLang: "ar",
        autoMerge: true,
        deleteOriginal: false,
        setDefaultSubtitle: false,
      },
    };
    store.jobs.push(unstarted);
    vi.mocked(apiInvoke).mockClear();

    await store.cancel(unstarted.id);
    expect(apiInvoke).not.toHaveBeenCalled();

    await store.cancel(job.id);
    expect(apiInvoke).toHaveBeenCalledWith("cancel_job", {
      request: { job_id: "pipeline-1" },
    });

    await store.togglePause(job.id);
    expect(job.paused).toBe(true);
    expect(apiInvoke).toHaveBeenCalledWith("pause_job", {
      request: { job_id: "pipeline-1" },
    });
    await store.togglePause(job.id);
    expect(job.paused).toBe(false);
    expect(apiInvoke).toHaveBeenCalledWith("resume_job", {
      request: { job_id: "pipeline-1" },
    });
  });

  it("cancels all active jobs and clears finished ones", async () => {
    const { store } = setup();
    await store.start(startParams, ["/videos/a.mkv"]);
    const active = store.jobs[0];
    const finished: BatchJob = {
      ...active,
      id: "finished",
      jobId: "pipeline-done",
      stage: "done",
      progress: 100,
      params: { ...active.params },
    };
    store.jobs.push(finished);
    vi.mocked(apiInvoke).mockClear();

    await store.cancelAll();
    expect(apiInvoke).toHaveBeenCalledTimes(1);
    expect(apiInvoke).toHaveBeenCalledWith("cancel_job", {
      request: { job_id: active.jobId },
    });

    store.clearFinished();
    expect(store.jobs).toHaveLength(1);
    expect(store.jobs[0].id).toBe(active.id);
  });

  it("computes overall progress as the mean of per-job progress", () => {
    const { store } = setup();
    store.jobs.push(
      {
        id: "one",
        path: "/a.mkv",
        name: "a",
        lang: "ar",
        stage: "translating",
        progress: 20,
        paused: false,
        params: {
          provider: "ollama",
          sourceLang: "en",
          targetLang: "ar",
          autoMerge: true,
          deleteOriginal: false,
          setDefaultSubtitle: false,
        },
      },
      {
        id: "two",
        path: "/b.mkv",
        name: "b",
        lang: "ar",
        stage: "done",
        progress: 100,
        paused: false,
        params: {
          provider: "ollama",
          sourceLang: "en",
          targetLang: "ar",
          autoMerge: true,
          deleteOriginal: false,
          setDefaultSubtitle: false,
        },
      }
    );
    expect(store.overallProgress).toBe(60);
  });

  it("skips the remaining jobs after a fatal engine error", async () => {
    const app = useAppStore();
    app.config = { theme: "dark", language: "en", search_online_before_translate: false };
    const batch = useBatchStore();
    batch.scannedFiles = [videoFile("/videos/a.mkv"), videoFile("/videos/b.mkv")];
    const store = useBatchJobsStore();
    vi.mocked(apiInvoke).mockRejectedValue(new Error("out_of_memory: gpu full"));

    await store.start(startParams, ["/videos/a.mkv", "/videos/b.mkv"]);

    expect(store.jobs).toHaveLength(2);
    expect(store.jobs[0].stage).toBe("error");
    expect(store.jobs[1].stage).toBe("skipped");
    expect(store.jobs[1].progress).toBe(0);
  });
});
