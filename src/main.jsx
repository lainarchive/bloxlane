import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const pages = { Launch: "play", Tweaks: "sliders", Settings: "settings" };
const busyStages = ["checking", "downloading", "extracting", "starting"];
const progressText = {
  checking: "Checking for Roblox updates…",
  downloading: "Downloading Roblox…",
  extracting: "Installing Roblox…",
  starting: "Starting Roblox…",
  started: "Roblox started.",
  error: "Could not launch Roblox.",
};
const graphicsOptions = [
  ["automatic", "Automatic"], ["d3d11", "Direct3D 11"], ["vulkan", "Vulkan"], ["open_gl", "OpenGL"],
];
const priorityOptions = [
  ["normal", "Normal"], ["above_normal", "Above normal"], ["high", "High"],
];
const iconPaths = {
  mark: "M4 16.5 12.7 4H20l-8.7 12.5H4ZM8 20h7.3L20 13.2",
  play: "m8 5 11 7-11 7V5Z",
  sliders: "M4 6h5m4 0h7M4 12h10m4 0h2M4 18h3m4 0h9M9 4v4m9 2v4m-11 2v4",
  settings: "m10 3-.7 2.4-2 .9L5 5.2 3 8.7l1.9 1.6v3.4L3 15.3l2 3.5 2.3-1.1 2 .9.7 2.4h4l.7-2.4 2-.9 2.3 1.1 2-3.5-1.9-1.6v-3.4L21 8.7l-2-3.5-2.3 1.1-2-.9L14 3h-4ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z",
  sun: "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
  moon: "M20.4 14.2A8.8 8.8 0 0 1 9.8 3.6 8.8 8.8 0 1 0 20.4 14.2Z",
  display: "M5 4.5h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2ZM12 17v3m-4 0h8",
  layers: "m3 8 9-5 9 5-9 5-9-5Zm0 4 9 5 9-5m-18 4 9 5 9-5",
  priority: "m6 12 6-6 6 6m-12 6 6-6 6 6",
  link: "m10 14 4-4m-6 6-1 1a3 3 0 0 1-4-4l4-4a3 3 0 0 1 4.2 0m2 8.4a3 3 0 0 0 4.2 0l4-4A3 3 0 0 0 17 9l-1 1",
  chevron: "m9 6 6 6-6 6",
  branch: "M6 7v10m12-8a7 7 0 0 1-7 7H6M8 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm12 2a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM8 19a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z",
};

function Icon({ name }) {
  return <svg aria-hidden="true" viewBox="0 0 24 24"><path d={iconPaths[name]} /></svg>;
}

function Group({ title, children }) {
  return <section className="group">
    <h2>{title}</h2>
    <div className="panel">{children}</div>
  </section>;
}

function Select({ label, value, options, onChange }) {
  return (
    <label className="row">
      {label}
      <select value={value} onChange={(event) => onChange(event.target.value)}>
        {options.map(([key, name]) => <option key={key} value={key}>{name}</option>)}
      </select>
    </label>
  );
}

function Toggle({ label, checked, onChange }) {
  return <label className="row">
    {label}
    <input type="checkbox" role="switch" checked={checked} onChange={(event) => onChange(event.target.checked)} />
  </label>;
}

function Launch({ progress, launching, saving, onLaunch, settings, links, navigate }) {
  const busy = launching || busyStages.includes(progress.stage);
  const ready = !busy && (progress.stage === "idle" || progress.stage === "started");
  const downloading = progress.stage === "downloading" && progress.total > 0;
  const status = progress.stage === "idle"
    ? (launching ? progressText.checking : "Ready to launch")
    : progressText[progress.stage];
  const option = (options, value) => options.find(([key]) => key === value)?.[1] ?? "—";
  const shortcuts = [
    ["display", "Graphics API", option(graphicsOptions, settings?.graphicsApi), "Tweaks"],
    ["layers", "MSAA", settings ? (settings.msaa == null ? "Roblox default" : `${settings.msaa}×`) : "—", "Tweaks"],
    ["priority", "Process priority", option(priorityOptions, settings?.priority), "Tweaks"],
    ["link", "Browser links", links == null ? "—" : links ? "Enabled" : "Not enabled", "Settings"],
  ];
  return <>
    <section className="panel launch-card">
      <div className="launch-row">
        <span className="player-icon">
          <svg aria-hidden="true" viewBox="0 0 24 24">
            <path fill="currentColor" stroke="none" fillRule="evenodd" d="m6.2 2.2 15.6 4-4 15.6-15.6-4z m4 7-1 4.6 4.6 1 1-4.6z" />
          </svg>
        </span>
        <div className="launch-copy">
          <h2>Roblox Player</h2>
          <p className="secondary" role="status">
            {ready && <span className="ready-dot" />}
            {status}
          </p>
        </div>
        <button className="primary play-button" type="button" onClick={onLaunch} disabled={busy || saving}>
          <Icon name="play" />Play Roblox
        </button>
      </div>
      {downloading ? (
        <progress aria-label="Roblox download" value={progress.downloaded} max={progress.total} />
      ) : busy ? <div className="progress-track indeterminate" role="progressbar" aria-label="Roblox launch progress" />
        : <div className="progress-track" aria-hidden="true" />}
    </section>
    {progress.stage === "error" && <p className="message error" role="alert">{progress.message}</p>}
    {progress.warning && <p className="message warning" role="alert">{progress.warning}</p>}
    <Group title="Quick setup">
      {shortcuts.map(([icon, label, value, page]) => (
        <button className="row shortcut" type="button" key={label} onClick={() => navigate(page)}>
          <Icon name={icon} /><span>{label}</span><span className="secondary">{value}</span><Icon name="chevron" />
        </button>
      ))}
    </Group>
  </>;
}

function Tweaks({ settings, update }) {
  const numbers = (values, suffix = "") => [["", "Roblox default"], ...values.map((value) => [String(value), value + suffix])];
  const number = (value) => value === "" ? null : Number(value);
  return <>
    <Group title="Graphics">
      <Select label="Graphics API" value={settings.graphicsApi} options={graphicsOptions}
        onChange={(value) => update("graphicsApi", value)} />
      <Select label="MSAA" value={settings.msaa ?? ""} options={numbers([1, 2, 4, 8], "×")}
        onChange={(value) => update("msaa", number(value))} />
      <Select label="Texture quality" value={settings.textureQuality ?? ""} options={numbers([0, 1, 2, 3])}
        onChange={(value) => update("textureQuality", number(value))} />
      <label className="row">
        Grass distance
        <input type="number" min="0" max="1000" placeholder="Roblox default"
          value={settings.grassDistance ?? ""} onChange={(event) => update("grassDistance", number(event.target.value))} />
      </label>
      <Toggle label="Disable DPI scaling" checked={settings.disableDpiScale}
        onChange={(value) => update("disableDpiScale", value)} />
    </Group>
    <Group title="Windows">
      <Select label="Process priority" value={settings.priority} options={priorityOptions}
        onChange={(value) => update("priority", value)} />
    </Group>
    <p className="secondary note">Use Roblox’s <strong>Maximum Frame Rate</strong> setting to cap FPS.</p>
  </>;
}

function Settings({ settings, update, links, register }) {
  return <>
    <Group title="Appearance">
      <Select label="Theme" value={settings.theme}
        options={[["dark", "Dark"], ["light", "Light"]]} onChange={(value) => update("theme", value)} />
    </Group>
    <Group title="Updates">
      <label className="row">
        Update channel
        <input value={settings.channel} maxLength={64} required pattern={"[A-Za-z0-9_\\-]+"}
          onChange={(event) => update("channel", event.target.value)} />
      </label>
      <Toggle label="Close Bloxlane after Roblox starts" checked={settings.closeOnLaunch}
        onChange={(value) => update("closeOnLaunch", value)} />
    </Group>
    <Group title="System">
      <div className="row">
        <span>Roblox browser links</span>
        {links === false ? <button type="button" className="control" onClick={register}>Enable browser links</button>
          : <span className="secondary" role="status">{links === true ? "Enabled" : "Checking status…"}</span>}
      </div>
    </Group>
  </>;
}

function App() {
  const [page, setPage] = useState("Launch");
  const [settings, setSettings] = useState(null);
  const [savedSettings, setSavedSettings] = useState(null);
  const [links, setLinks] = useState(null);
  const [progress, setProgress] = useState({ stage: "idle" });
  const [launching, setLaunching] = useState(false);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const theme = settings?.theme;

  useEffect(() => {
    let active = true;
    let receivedProgress = false;
    const listener = listen("launch-progress", ({ payload }) => {
      receivedProgress = true;
      if (!active) return;
      if (payload.stage === "checking" || payload.stage === "error") setPage("Launch");
      setProgress(payload);
    });
    listener.then(() => invoke("get_progress")).then((result) => {
      if (active && !receivedProgress) setProgress(result);
    }).catch((error) => { if (active) setError(String(error)); });
    invoke("get_settings").then((result) => {
      if (active) {
        setSettings(result);
        setSavedSettings(result);
      }
    })
      .catch((error) => { if (active) setError(String(error)); });
    invoke("browser_links_registered").then((result) => { if (active) setLinks(result); })
      .catch((error) => { if (active) setError(String(error)); });
    return () => {
      active = false;
      listener.then((unlisten) => unlisten(), () => {});
    };
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = theme ?? "dark";
  }, [theme]);

  function update(key, value) {
    setNotice("");
    setError("");
    setSettings((previous) => ({ ...previous, [key]: value }));
  }

  async function save(event) {
    event.preventDefault();
    setSaving(true);
    setError("");
    setNotice("");
    try {
      await invoke("save_settings", { settings });
      setSavedSettings(settings);
      setNotice("Saved. Tweaks apply the next time Roblox opens.");
    } catch (error) {
      setError(String(error));
    } finally {
      setSaving(false);
    }
  }

  async function toggleTheme() {
    const nextTheme = theme === "light" ? "dark" : "light";
    const nextSettings = { ...savedSettings, theme: nextTheme };
    setSaving(true);
    setError("");
    setNotice("");
    try {
      await invoke("save_settings", { settings: nextSettings });
      setSavedSettings(nextSettings);
      setSettings((previous) => ({ ...previous, theme: nextTheme }));
    } catch (error) {
      setError(String(error));
    } finally {
      setSaving(false);
    }
  }

  async function register() {
    setError("");
    setLinks(null);
    try {
      await invoke("register_browser_links");
      setLinks(true);
    } catch (error) {
      setLinks(false);
      setError(String(error));
    }
  }

  async function launch() {
    setLaunching(true);
    setError("");
    try {
      await invoke("launch");
    } catch (error) {
      setProgress({ stage: "error", message: String(error) });
    } finally {
      setLaunching(false);
    }
  }

  return <div className="launcher">
    <aside className="sidebar">
      <div className="wordmark"><Icon name="mark" />bloxlane</div>
      <nav aria-label="Launcher">
        {Object.entries(pages).map(([name, icon]) => (
          <button key={name} aria-current={page === name ? "page" : undefined} onClick={() => setPage(name)}>
            <Icon name={icon} />{name}
          </button>
        ))}
      </nav>
      <footer>
        <span className="channel secondary" title={savedSettings?.channel}>
          <Icon name="branch" /><span>{savedSettings?.channel ?? "—"}</span>
        </span>
        <button className="control theme-button" type="button" onClick={toggleTheme} disabled={!savedSettings || saving}
          aria-label={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}>
          <Icon name={theme === "light" ? "moon" : "sun"} />
        </button>
      </footer>
    </aside>
    <main key={page}>
      <h1>{page}</h1>
      {page === "Launch" ? (
        <Launch progress={progress} launching={launching} saving={saving} onLaunch={launch}
          settings={savedSettings} links={links} navigate={setPage} />
      ) : settings && (
        <form onSubmit={save}>
          <fieldset disabled={saving}>
            {page === "Tweaks" ? <Tweaks settings={settings} update={update} /> :
              <Settings settings={settings} update={update} links={links} register={register} />}
            <footer className="form-actions">
              <button className="primary">{saving ? "Saving…" : "Save settings"}</button>
              {notice && <p className="secondary" role="status">{notice}</p>}
            </footer>
          </fieldset>
        </form>
      )}
      {error && <p className="message error" role="alert">{error}</p>}
    </main>
  </div>;
}

createRoot(document.getElementById("root")).render(<App />);
