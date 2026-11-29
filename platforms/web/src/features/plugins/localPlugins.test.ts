import { beforeEach, describe, expect, it } from "vitest";
import {
  MAX_LOCAL_PLUGIN_BYTES,
  createMemoryLocalPluginStorage,
  derivePluginName,
  formatBytes,
  setLocalPluginStorageForTesting,
  stripCssImports,
  useLocalPlugins,
  validateLocalPluginFile,
} from "./localPlugins";

describe("local plugin validation", () => {
  it("accepts supported extensions up to exactly 10 MB", () => {
    expect(validateLocalPluginFile({ name: "my-plugin.js", size: 1024 })).toEqual({
      ok: true,
      kind: "js",
    });
    expect(validateLocalPluginFile({ name: "module.mjs", size: MAX_LOCAL_PLUGIN_BYTES })).toEqual({
      ok: true,
      kind: "mjs",
    });
    expect(validateLocalPluginFile({ name: "theme.css", size: 512 })).toEqual({
      ok: true,
      kind: "css",
    });
    expect(validateLocalPluginFile({ name: "bundle.json", size: 2048 })).toEqual({
      ok: true,
      kind: "json",
    });
  });

  it("rejects files over 10 MB with actual size and 10 MB limit", () => {
    const tooLarge = MAX_LOCAL_PLUGIN_BYTES + 1;
    const res = validateLocalPluginFile({ name: "huge.js", size: tooLarge });
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.error).toContain("10 MB");
      expect(res.error).toContain(formatBytes(tooLarge));
    }

    const fifteenMb = 15 * 1024 * 1024;
    const res2 = validateLocalPluginFile({ name: "massive.css", size: fifteenMb });
    expect(res2.ok).toBe(false);
    if (!res2.ok) {
      expect(res2.error).toContain("15.00 MB");
      expect(res2.error).toContain("10 MB");
    }
  });

  it("rejects unsupported file extensions", () => {
    const res = validateLocalPluginFile({ name: "script.exe", size: 100 });
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.error).toContain("Unsupported file type");
    }

    expect(validateLocalPluginFile({ name: "photo.png", size: 100 }).ok).toBe(false);
    expect(validateLocalPluginFile({ name: "README", size: 100 }).ok).toBe(false);
  });
});

describe("local plugin helpers", () => {
  it("strips @import rules from CSS plugins", () => {
    const raw = `
      @import url("https://evil.example/a.css");
      @import 'other.css';
      :root { --oc-primary: #ff7a18; }
    `;
    const cleaned = stripCssImports(raw);
    expect(cleaned).not.toContain("@import");
    expect(cleaned).toContain("--oc-primary: #ff7a18");
  });

  it("derives plugin name from JSON manifest or filename stem", () => {
    expect(derivePluginName("manifest.json", "json", JSON.stringify({ name: "Neon Pack" }))).toBe(
      "Neon Pack",
    );
    expect(derivePluginName("cool-tweak.css", "css", "body{}")).toBe("cool-tweak");
    expect(derivePluginName("broken.json", "json", "{not-json")).toBe("broken");
  });
});

describe("local plugin store persistence & lifecycle", () => {
  beforeEach(() => {
    const storage = createMemoryLocalPluginStorage();
    setLocalPluginStorageForTesting(storage);
    useLocalPlugins.setState({ plugins: [], loaded: false, errors: {} });
  });

  it("uploads, toggles, persists, and deletes local plugins", async () => {
    const file = new File([":root { --oc-primary: #22c55e; }"], "green-accent.css", {
      type: "text/css",
    });

    const uploaded = await useLocalPlugins.getState().uploadFile(file);
    expect(uploaded.name).toBe("green-accent");
    expect(uploaded.kind).toBe("css");
    expect(uploaded.enabled).toBe(true);
    expect(useLocalPlugins.getState().plugins).toHaveLength(1);

    await useLocalPlugins.getState().setEnabled(uploaded.id, false);
    expect(useLocalPlugins.getState().plugins[0]?.enabled).toBe(false);

    useLocalPlugins.setState({ plugins: [], loaded: false, errors: {} });
    await useLocalPlugins.getState().hydrate();
    expect(useLocalPlugins.getState().plugins).toHaveLength(1);
    expect(useLocalPlugins.getState().plugins[0]?.enabled).toBe(false);

    await useLocalPlugins.getState().remove(uploaded.id);
    expect(useLocalPlugins.getState().plugins).toHaveLength(0);
  });

  it("rejects oversized files in uploadFile before storing", async () => {
    const oversized = {
      name: "oversized.js",
      size: MAX_LOCAL_PLUGIN_BYTES + 1024,
      text: async () => "",
    } as unknown as File;

    await expect(useLocalPlugins.getState().uploadFile(oversized)).rejects.toThrow("10 MB");
    expect(useLocalPlugins.getState().plugins).toHaveLength(0);
  });
});