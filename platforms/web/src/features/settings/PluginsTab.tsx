import { useEffect, useMemo, useRef, useState } from "react";
import { AlertCircle, FileCode2, Puzzle, Search, Trash2, Upload } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { cn } from "../../lib/cn";
import { PLUGINS } from "../plugins/registry";
import { usePlugins } from "../plugins/store";
import {
  ALLOWED_LOCAL_PLUGIN_EXTENSIONS,
  formatBytes,
  useLocalPlugins,
  validateLocalPluginFile,
  type LocalPluginMeta,
} from "../plugins/localPlugins";
import type { Plugin, PluginSetting } from "../plugins/types";
import { SectionTitle } from "./controls";
import { t, tNodes } from "../../lib/i18n";

function SettingControl({ plugin, setting }: { plugin: Plugin; setting: PluginSetting }) {
  const value = usePlugins((s) => s.getSetting(plugin.id, setting.key));
  const setSetting = usePlugins((s) => s.setSetting);

  const label = <label className="text-xs font-medium text-ink-secondary">{setting.label}</label>;

  if (setting.type === "boolean") {
    return (
      <div className="flex items-center justify-between gap-3">
        {label}
        <input
          type="checkbox"
          checked={Boolean(value)}
          onChange={(e) => setSetting(plugin.id, setting.key, e.target.checked)}
          className="size-4 accent-primary"
        />
      </div>
    );
  }

  if (setting.type === "color") {
    return (
      <div className="flex items-center justify-between gap-3">
        {label}
        <input
          type="color"
          value={String(value ?? setting.default)}
          onChange={(e) => setSetting(plugin.id, setting.key, e.target.value)}
          className="size-7 cursor-pointer rounded border border-border bg-transparent"
        />
      </div>
    );
  }

  return (
    <div className="flex items-center justify-between gap-3">
      {label}
      <select
        value={String(value ?? setting.default)}
        onChange={(e) => setSetting(plugin.id, setting.key, e.target.value)}
        className="rounded-lg border border-border bg-surface-1 px-2 py-1 text-sm outline-none focus:border-primary"
      >
        {setting.options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </div>
  );
}

function PluginCard({ plugin }: { plugin: Plugin }) {
  const enabled = usePlugins((s) => s.isEnabled(plugin.id));
  const setEnabled = usePlugins((s) => s.setEnabled);

  return (
    <li className="border border-border bg-surface-2 p-3.5">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="text-sm font-medium">{plugin.name}</p>
          <p className="font-mono text-[11px] text-ink-muted">by {plugin.authors.join(", ")}</p>
        </div>
        <Button
          type="button"
          size="sm"
          variant={enabled ? "primary" : "secondary"}
          onClick={() => setEnabled(plugin.id, !enabled)}
        >
          {enabled ? t("pluginsTab.enabled") : t("pluginsTab.enable")}
        </Button>
      </div>
      <p className="mt-2 text-sm text-ink-secondary">{plugin.description}</p>

      {enabled && plugin.settings && plugin.settings.length > 0 && (
        <div className="mt-3 space-y-2 border-t border-border pt-3">
          {plugin.settings.map((setting) => (
            <SettingControl key={setting.key} plugin={plugin} setting={setting} />
          ))}
        </div>
      )}
    </li>
  );
}

function LocalPluginCard({
  plugin,
  error,
}: {
  plugin: LocalPluginMeta;
  error?: string;
}) {
  const setEnabled = useLocalPlugins((s) => s.setEnabled);
  const remove = useLocalPlugins((s) => s.remove);
  const [busy, setBusy] = useState(false);

  const toggle = async () => {
    setBusy(true);
    try {
      await setEnabled(plugin.id, !plugin.enabled);
    } finally {
      setBusy(false);
    }
  };

  const onDelete = async () => {
    setBusy(true);
    try {
      await remove(plugin.id);
    } finally {
      setBusy(false);
    }
  };

  return (
    <li className="border border-border bg-surface-2 p-3.5">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <FileCode2 aria-hidden className="size-4 shrink-0 text-primary" />
            <p className="truncate text-sm font-medium text-ink">{plugin.name}</p>
            <span className="border border-border-strong bg-surface-3 px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-ink-secondary">
              .{plugin.kind}
            </span>
            <span className="font-mono text-[11px] tabular-nums text-ink-muted">
              {formatBytes(plugin.size)}
            </span>
          </div>
          <p className="mt-1 truncate font-mono text-[11px] text-ink-muted">{plugin.filename}</p>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            variant={plugin.enabled ? "primary" : "secondary"}
            disabled={busy}
            onClick={() => void toggle()}
          >
            {plugin.enabled ? t("pluginsTab.enabled") : t("pluginsTab.enable")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            disabled={busy}
            aria-label={`Delete ${plugin.name}`}
            className="text-danger hover:text-danger"
            onClick={() => void onDelete()}
          >
            <Trash2 aria-hidden className="size-4" />
          </Button>
        </div>
      </div>
      {error && (
        <p role="alert" className="mt-2 flex items-center gap-1.5 text-xs text-danger">
          <AlertCircle aria-hidden className="size-3.5 shrink-0" />
          {error}
        </p>
      )}
    </li>
  );
}

function LocalPluginsSection() {
  const plugins = useLocalPlugins((s) => s.plugins);
  const loaded = useLocalPlugins((s) => s.loaded);
  const errors = useLocalPlugins((s) => s.errors);
  const hydrate = useLocalPlugins((s) => s.hydrate);
  const uploadFile = useLocalPlugins((s) => s.uploadFile);
  const inputRef = useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [uploadError, setUploadError] = useState<string | null>(null);

  useEffect(() => {
    if (!loaded) void hydrate();
  }, [loaded, hydrate]);

  const handleFiles = async (fileList: FileList | File[]) => {
    const files = Array.from(fileList);
    if (files.length === 0) return;
    setUploadError(null);
    setUploading(true);
    try {
      for (const file of files) {
        const validation = validateLocalPluginFile(file);
        if (!validation.ok) {
          setUploadError(validation.error);
          return;
        }
        await uploadFile(file);
      }
    } catch (err) {
      setUploadError(err instanceof Error ? err.message : "Failed to upload plugin.");
    } finally {
      setUploading(false);
      if (inputRef.current) inputRef.current.value = "";
    }
  };

  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <SectionTitle>Upload Local Plugin</SectionTitle>
        <span className="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
          Max 10 MB · {ALLOWED_LOCAL_PLUGIN_EXTENSIONS.join(" ")}
        </span>
      </div>

      <div
        onDragOver={(e) => {
          e.preventDefault();
          setDragging(true);
        }}
        onDragLeave={(e) => {
          if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
          setDragging(false);
        }}
        onDrop={(e) => {
          e.preventDefault();
          setDragging(false);
          if (e.dataTransfer.files.length > 0) void handleFiles(e.dataTransfer.files);
        }}
        className={cn(
          "flex flex-col items-center justify-center gap-2 border border-dashed px-4 py-6 text-center transition-colors",
          dragging
            ? "border-primary bg-primary-soft"
            : "border-border-strong bg-surface-2 hover:border-primary/60",
        )}
      >
        <input
          ref={inputRef}
          type="file"
          accept={ALLOWED_LOCAL_PLUGIN_EXTENSIONS.join(",")}
          multiple
          className="hidden"
          onChange={(e) => {
            if (e.target.files) void handleFiles(e.target.files);
          }}
        />
        <Upload aria-hidden className="size-5 text-primary" />
        <div className="space-y-1">
          <p className="text-sm font-medium text-ink">
            Drop a local plugin file here, or choose from disk
          </p>
          <p className="text-xs text-ink-muted">
            Supports <code className="font-mono">.js</code>, <code className="font-mono">.mjs</code>,{" "}
            <code className="font-mono">.css</code>, and <code className="font-mono">.json</code>{" "}
            bundles up to 10 MB. Stored locally in IndexedDB and loaded only on this device.
          </p>
        </div>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          loading={uploading}
          onClick={() => inputRef.current?.click()}
          className="mt-1"
        >
          <Upload aria-hidden className="size-4" />
          Choose Plugin File
        </Button>
      </div>

      {uploadError && (
        <div
          role="alert"
          className="flex items-start gap-2 border border-danger/50 bg-danger/10 px-3 py-2 text-xs text-danger"
        >
          <AlertCircle aria-hidden className="mt-0.5 size-4 shrink-0" />
          <span>{uploadError}</span>
        </div>
      )}

      {plugins.length > 0 && (
        <div className="space-y-2 pt-1">
          <p className="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
            Local Plugins ({plugins.length})
          </p>
          <ul className="space-y-2">
            {plugins.map((plugin) => (
              <LocalPluginCard key={plugin.id} plugin={plugin} error={errors[plugin.id]} />
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

export function PluginsTab() {
  const [query, setQuery] = useState("");
  const enabledCount = usePlugins((s) => s.enabled.length);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return PLUGINS;
    return PLUGINS.filter(
      (p) => p.name.toLowerCase().includes(q) || p.description.toLowerCase().includes(q),
    );
  }, [query]);

  return (
    <div className="space-y-6">
      <LocalPluginsSection />

      <div className="space-y-4 border-t border-border pt-6">
        <SectionTitle>Bundled Marketplace Plugins</SectionTitle>

        <div className="flex items-start gap-3 border border-border bg-surface-2 px-3 py-2.5">
          <Puzzle aria-hidden className="mt-0.5 size-4 shrink-0 text-ink-secondary" />
          <p className="text-xs text-ink-secondary">
            {tNodes(
              "pluginsTab.intro",
              {
                repo: (
                  <a
                    href="https://github.com/Orang-Studio/orangchat-marketplace"
                    target="_blank"
                    rel="noreferrer"
                    className="oc-link"
                  >
                    {t("pluginsTab.seeTheMarketplaceRepo")}
                  </a>
                ),
              },
              { count: enabledCount },
            )}
          </p>
        </div>

        <div className="relative">
          <Search
            aria-hidden
            className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-ink-muted"
          />
          <input
            aria-label={t("pluginsTab.searchPlugins")}
            placeholder={t("pluginsTab.searchPlugins")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="h-10 w-full border border-border bg-surface-1 pl-9 pr-3 text-sm outline-none focus:border-primary"
          />
        </div>

        {filtered.length === 0 ? (
          <p className="py-8 text-center text-sm text-ink-muted">
            {t("pluginsTab.noPluginsMatch", { query })}
          </p>
        ) : (
          <ul className="space-y-2">
            {filtered.map((plugin) => (
              <PluginCard key={plugin.id} plugin={plugin} />
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}