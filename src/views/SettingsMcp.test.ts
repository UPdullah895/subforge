import { describe, it, expect, vi, beforeEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { i18n } from "../i18n";

vi.mock("../api/client", () => ({ apiInvoke: vi.fn(), isTauri: () => false }));
vi.mock("../utils/dialog", () => ({ open: vi.fn() }));

import { apiInvoke } from "../api/client";
import SettingsView from "./SettingsView.vue";

const toolStatus = [
  { id: "ffmpeg", source: "bundled", path: "/b/ffmpeg", version: "7", error: null },
];

const mcpTools = [
  { name: "list_tracks", description: "List every track in a media file." },
  { name: "extract_subtitles", description: "Extract embedded subtitles to files." },
];

function setup(port = 8123) {
  setActivePinia(createPinia());
  vi.mocked(apiInvoke).mockImplementation(async (cmd: string) => {
    if (cmd === "load_config") {
      return {
        theme: "dark",
        language: "en",
        mcp_enabled: false,
        mcp_transport: "http",
        mcp_port: port,
      };
    }
    if (cmd === "get_tool_status") return toolStatus;
    if (cmd === "get_opensubtitles_status") {
      return {
        configured: false,
        username: "",
        api_key: "",
        password_set: false,
      };
    }
    if (cmd === "check_subsource_status") {
      return { configured: false, reachable: false, reason: "not_configured" };
    }
    if (cmd === "mcp_status") {
      return {
        state: "stopped",
        source: "path",
        binary: "/usr/local/bin/subforge-mcp",
        version: "subforge-mcp 0.4.5",
        transport: "http",
        endpoint: `http://127.0.0.1:${port}/mcp`,
        port,
        error: null,
      };
    }
    if (cmd === "mcp_tools") return mcpTools;
    return undefined;
  });
  return mount(SettingsView, {
    global: {
      plugins: [i18n],
      stubs: { DependenciesPanel: true, SetupInstructions: true },
    },
  });
}

async function openMcp(w: ReturnType<typeof setup>) {
  const button = w.findAll("nav button").find((b) => b.text() === "MCP");
  expect(button).toBeTruthy();
  await button!.trigger("click");
  await flushPromises();
}

describe("SettingsView MCP section", () => {
  beforeEach(() => vi.clearAllMocks());

  it("adds an MCP entry to the settings rail", async () => {
    const w = setup();
    await flushPromises();
    const labels = w.findAll("nav button").map((b) => b.text());
    expect(labels).toContain("MCP");
    expect(labels.indexOf("MCP")).toBe(labels.indexOf("Tools & dependencies") + 1);
  });

  it("shows the tool names returned by mcp_tools when the section opens", async () => {
    const w = setup();
    await flushPromises();
    expect(apiInvoke).not.toHaveBeenCalledWith("mcp_tools");

    await openMcp(w);

    expect(apiInvoke).toHaveBeenCalledWith("mcp_tools");
    const toolsCard = w.get('[data-testid="mcp-tools-card"]');
    expect(toolsCard.text()).toContain("list_tracks");
    expect(toolsCard.text()).toContain("extract_subtitles");
  });

  it("puts the configured port in the client configuration", async () => {
    const w = setup(8123);
    await flushPromises();
    await openMcp(w);

    const config = w.get('[data-testid="mcp-client-config"]').text();
    expect(config).toContain("http://127.0.0.1:8123/mcp");
    expect(w.get('[data-testid="mcp-endpoint"]').text()).toBe("http://127.0.0.1:8123/mcp");
  });

  it("shows the security note in HTTP mode", async () => {
    const w = setup();
    await flushPromises();
    await openMcp(w);

    const note = w.get('[data-testid="mcp-security-note"]');
    expect(note.text()).toContain("no authentication");
    expect(note.text()).toContain("machine you trust");
  });
});
