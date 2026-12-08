import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const pages = ["Launch", "Tweaks", "Settings"];
const busyStages = ["checking", "downloading", "extracting", "starting"];
const progressText = {
  idle: "Check for updates and open Roblox.",
  checking: "Checking for Roblox updates…",
  downloading: "Downloading Roblox…",
  extracting: "Installing Roblox…",
  starting: "Starting Roblox…",
  started: "Roblox started.",
  error: "Could not launch Roblox.",
};

function Select({ label, value, options, onChange }) {
  return (
    <label>
      {label}
      <select value={value} onChange={(event) => onChange(event.target.value)}>
        {options.map(([key, name]) => <option key={key} value={key}>{name}</option>)}
      </select>
    </label>
  );
}

function Launch({ progress, disabled, onLaunch }) {
  return <>
    <button onClick={onLaunch} disabled={disabled}>Play Roblox</button>
    <p role="status">{progressText[progress.stage]}</p>
    {progress.stage === "downloading" && (
      <progress aria-label="Roblox download" value={progress.downloaded} max={progress.total} />
    )}
    {progress.stage === "error" && <p role="alert">{progress.message}</p>}
    {progress.warning && <p role="alert">{progress.warning}</p>}
  </>;
}

function Tweaks({ settings, update }) {
  const numbers = (values) => [["", "Roblox default"], ...values.map((value) => [String(value), String(value)])];
  const number = (value) => value === "" ? null : Number(value);
  return <>
    <Select label="Graphics API" value={settings.graphicsApi} options={[
      ["automatic", "Automatic"], ["d3d11", "Direct3D 11"], ["vulkan", "Vulkan"], ["open_gl", "OpenGL"],
    ]} onChange={(value) => update("graphicsApi", value)} />
    <Select label="MSAA samples" value={settings.msaa ?? ""} options={numbers([1, 2, 4, 8])}
      onChange={(value) => update("msaa", number(value))} />
    <Select label="Texture quality" value={settings.textureQuality ?? ""} options={numbers([0, 1, 2, 3])}
      onChange={(value) => update("textureQuality", number(value))} />
    <label>
      <input type="checkbox" checked={settings.disableDpiScale}
        onChange={(event) => update("disableDpiScale", event.target.checked)} />
      Disable Roblox DPI scaling
    </label>
    <label>
      Grass distance
      <input type="number" min="0" max="1000" placeholder="Roblox default"
        value={settings.grassDistance ?? ""} onChange={(event) => update("grassDistance", number(event.target.value))} />
    </label>
    <Select label="Process priority" value={settings.priority} options={[
      ["normal", "Normal"], ["above_normal", "Above normal"], ["high", "High"],
    ]} onChange={(value) => update("priority", value)} />
    <small>For FPS limits, change Maximum Frame Rate in Roblox. Roblox does not allow the old FPS-cap Fast Flag.</small>
  </>;
}

function Settings({ settings, update, links, register }) {
  return <>
    <Select label="Theme" value={settings.theme}
      options={[["dark", "Dark"], ["light", "Light"]]} onChange={(value) => update("theme", value)} />
    <label>
      Update channel
      <input value={settings.channel} maxLength={64} required pattern={"[A-Za-z0-9_\\-]+"}
        onChange={(event) => update("channel", event.target.value)} />
    </label>
    <label>
      <input type="checkbox" checked={settings.closeOnLaunch}
        onChange={(event) => update("closeOnLaunch", event.target.checked)} />
      Close Bloxlane after Roblox starts
    </label>
    <button type="button" onClick={register} disabled={links !== false}>
      {links === true ? "Roblox browser links enabled" : "Open Roblox browser links with Bloxlane"}
    </button>
  </>;
}

function App() {
  const [page, setPage] = useState("Launch");
  const [settings, setSettings] = useState(null);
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
    invoke("get_settings").then((result) => { if (active) setSettings(result); })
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
      setNotice("Saved. Tweaks apply the next time Roblox opens.");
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

  return <>
    <header>
      <strong>Bloxlane</strong>
      <nav aria-label="Launcher">
        {pages.map((name) => (
          <button key={name} aria-current={page === name ? "page" : undefined} onClick={() => setPage(name)}>
            {name}
          </button>
        ))}
      </nav>
    </header>
    <main>
      <h1>{page}</h1>
      {page === "Launch" ? (
        <Launch progress={progress} disabled={launching || saving || busyStages.includes(progress.stage)} onLaunch={launch} />
      ) : settings && (
        <form onSubmit={save}>
          {page === "Tweaks" ? <Tweaks settings={settings} update={update} /> :
            <Settings settings={settings} update={update} links={links} register={register} />}
          <button disabled={saving}>Save settings</button>
          {notice && <p role="status">{notice}</p>}
        </form>
      )}
      {error && <p role="alert">{error}</p>}
    </main>
  </>;
}

createRoot(document.getElementById("root")).render(<App />);
