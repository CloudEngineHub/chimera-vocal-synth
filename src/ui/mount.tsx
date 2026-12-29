import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App, fetchLateFiles } from "./App.tsx";
import { PRESETS } from "./body.ts";
import { useStore } from "./store.ts";
import { useSpeech } from "./speech.ts";
import { engine } from "../audio/AudioEngine.ts";
import { inPlugin } from "../audio/pluginBridge.ts";

export async function mount(root: HTMLElement): Promise<void> {
  // the stores start from the plugin's state, or a first render would show (and a control could send) defaults
  if (inPlugin) await (await import("./pluginState.ts")).attachToPlugin();
  // A direct listening link. The first press of Speak starts audio, as usual.
  else if (new URLSearchParams(window.location.search).get("voice") === "california") {
    useStore.getState().setMode("speak");
    useStore.getState().setBody(PRESETS.female);
    useSpeech.setState({ openInEnglish: true, california: true });
  }
  // console/debug handle (used by the browser smoke test)
  (window as unknown as { __chimeraEngine: typeof engine }).__chimeraEngine = engine;
  root.replaceChildren();
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  // after the first paint's work; the plugin serves its own page, which no deploy replaces
  if (!inPlugin) setTimeout(fetchLateFiles, 1500);
}
