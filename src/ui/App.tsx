import { lazy, Suspense, useEffect, useState } from "react";
import { useStore } from "./store.ts";
import { engine } from "../audio/AudioEngine.ts";
import { inPlugin } from "../audio/pluginBridge.ts";
import { AnatomyView } from "./components/AnatomyView.tsx";
import { TubeView } from "./components/TubeView.tsx";
import { Stroboscope } from "./components/Stroboscope.tsx";
import { SpectrumView } from "./components/SpectrumView.tsx";
import { VowelMap } from "./components/VowelMap.tsx";
import { VoiceControls } from "./components/VoiceControls.tsx";
import { Keys, MidiButton } from "./components/Keys.tsx";
import { ActionBar, PrimaryButton } from "./components/ActionBar.tsx";
import { Menu, Segmented, Toggle } from "./components/Controls.tsx";
import { Chip, Screen } from "./components/Screen.tsx";
import { SpeakRight, speechInfo, speechSlots, speechWords } from "./components/SpeakPanel.tsx";
import { BestiaryRight } from "./components/BestiaryPanel.tsx";
import { CreatureView } from "./components/CreatureView.tsx";
import { ViewBoundary } from "./components/ViewBoundary.tsx";
import { BeatboxRight, BeatOverlay, beatInfo, beatSlots } from "./components/BeatboxPanel.tsx";
import { SingRight, singInfo, singWords } from "./components/SingPanel.tsx";
import type { Mode } from "./store.ts";
import type { BodyName } from "../worklet/protocol.ts";
import { BodyPad } from "./components/BodyPad.tsx";
import { ResizeGrip } from "./components/ResizeGrip.tsx";
import { presetOf, PRESETS } from "./body.ts";
import { useSing } from "./singing.ts";
import { readAsEnglish, useSpeech } from "./speech.ts";
import { chooseBody, pickVoice, voiceChoiceOf, voiceGroupOf, voiceMenu } from "./voices.ts";

// three.js stays out of the first load; `fetchLateFiles` brings it in soon after
const load3D = () => import("./components/AnatomyView3D.tsx");
const AnatomyView3D = lazy(() => load3D().then((m) => ({ default: m.AnatomyView3D })));
// the duet page (`?show=<id>`): two 3D heads replaying a pre-rendered song
const DuetPage = lazy(() => import("./components/DuetPage.tsx").then((m) => ({ default: m.DuetPage })));

/**
 * Fetch what the page only uses on a later click (the worklet, the 3D head). A deploy deletes the
 * old build's files, so a page open across one can't fetch them any more: 3D blanked the page.
 * One after the other: WebKit never retries a failed import, so 3D is only tried early when the
 * connection has just worked. If either fails, the click fetches it as before.
 */
function fetchLateFiles(): void {
  engine.keepWorklet().then(load3D).catch(() => {});
}

/** the show to play, from `?show=<id>` (a plain folder name under public/shows) */
function showId(): string | null {
  const id = new URLSearchParams(window.location.search).get("show");
  return id && /^[\w-]+$/.test(id) ? id : null;
}

function TopBar() {
  const started = useStore((s) => s.started);
  const volume = useStore((s) => s.volume);
  const setVolume = useStore((s) => s.setVolume);
  const mode = useStore((s) => s.mode);
  const setMode = useStore((s) => s.setMode);
  const light = useStore((s) => s.lightAudio);
  const [load, setLoad] = useState(0);
  const [stopped, setStopped] = useState<string | null>(null);
  useEffect(() => {
    const id = setInterval(() => {
      setLoad(engine.load);
      if (inPlugin) setStopped(engine.error);
    }, 500);
    return () => clearInterval(id);
  }, []);
  return (
    <header className="topbar">
      <div className="brand">
        <span className="wordmark">Chimera</span>
        <span className="tagline">A voice grown from a simulated airway</span>
      </div>
      <Segmented<Mode>
        label="Mode"
        value={mode}
        onChange={setMode}
        options={
          inPlugin
            ? [
                { value: "sing", label: "Sing" },
                { value: "play", label: "Play" },
                { value: "speak", label: "Speak" },
                { value: "beatbox", label: "Beatbox" },
              ]
            : [
                { value: "play", label: "Play" },
                { value: "speak", label: "Speak" },
                { value: "sing", label: "Sing" },
                { value: "bestiary", label: "Bestiary" },
                { value: "beatbox", label: "Beatbox" },
              ]
        }
      />
      <div className="topbar-right">
        <label className="volume">
          <span className="volume-name">Volume</span>
          {/* on a phone, instead of the name */}
          <svg className="volume-icon" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
            <path d="M2 6h3l4-3.5v11L5 10H2zM11.5 5.5a3.5 3.5 0 0 1 0 5" fill="none" stroke="currentColor" strokeWidth="1.2" />
          </svg>
          <input type="range" aria-label="Volume" min={0} max={1} step={0.01} value={volume} onChange={(e) => setVolume(Number(e.target.value))} style={{ "--pos": `${volume * 100}%` } as React.CSSProperties} />
        </label>
        {stopped ? (
          <span className="load error">{stopped}</span>
        ) : started ? (
          <span className="load" title={"Share of the audio thread's time budget used by the simulation" + (light ? ". This device couldn't keep up at 48 kHz, so the voice runs at 32 kHz: lighter, a little duller. Reload to try 48 kHz again." : "")}>
            Engine load {Math.round(load * 100)} %{light && " · 32 kHz"}
          </span>
        ) : null}
        {!inPlugin && (
          <a className="plugin-link" href="/plugin/" title="CHIMERA as a CLAP, VST3 and AU plugin for your DAW">
            Plugin
          </a>
        )}
        {!inPlugin && (
          <a className="repo-link" href="https://github.com/jamesondh/chimera-vocal-synth" target="_blank" rel="noreferrer" aria-label="Source code on GitHub" title="Source code on GitHub">
            <svg viewBox="0 0 16 16" width="18" height="18" aria-hidden="true">
              <path
                fill="currentColor"
                d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"
              />
            </svg>
          </a>
        )}
      </div>
    </header>
  );
}

function ViewToggles() {
  const view = useStore((s) => s.view);
  const setView = useStore((s) => s.setView);
  const bestiary = useStore((s) => s.mode === "bestiary");
  return (
    <div className="view-toggles">
      {!bestiary && <Toggle label="3D" checked={view.threeD} onChange={(v) => setView({ threeD: v })} />}
      <Toggle label="Pressure" title="Sound pressure along the airway" checked={view.pressure} onChange={(v) => setView({ pressure: v })} />
      {!bestiary && <Toggle label="Airflow" checked={view.particles} onChange={(v) => setView({ particles: v })} />}
      <Toggle label={bestiary ? "Labels" : "Measure"} title={bestiary ? undefined : "Measurements on the head"} checked={view.calipers} onChange={(v) => setView({ calipers: v })} />
      {!bestiary && <Toggle label="Grid" checked={view.grid} onChange={(v) => setView({ grid: v })} />}
    </div>
  );
}

/**
 * The voice, in the head's header, then its body: three presets and the triangle between them (for
 * the voice, the plugin's bridge carries no tract length or register, so there it has only Speak's
 * two readings, on the Speak tab).
 */
function BodyControl() {
  const body = useStore((s) => s.body);
  const setBody = useStore((s) => s.setBody);
  const register = useStore((s) => s.register);
  const source = useStore((s) => s.source);
  const vibrato = useSing((s) => s.vibrato);
  const speak = useStore((s) => s.mode === "speak");
  // in the plugin the chips are the body alone
  const lit = inPlugin ? presetOf(body) : voiceGroupOf(body, voiceChoiceOf(body, register, source, vibrato), register);
  return (
    <div className="body-control">
      {(!inPlugin || speak) && <VoiceMenu />}
      <div className="body-row">
        <Segmented<BodyName>
          label="Body"
          value={lit}
          onChange={inPlugin ? (b) => setBody(PRESETS[b]) : chooseBody}
          options={[
            { value: "male", label: "Male" },
            { value: "female", label: "Female" },
            { value: "child", label: "Child" },
          ]}
        />
        <BodyPad />
      </div>
    </div>
  );
}

/** The voices (#184) and Speak's accent, in one menu: what it lists and says is `voiceMenu`'s. */
function VoiceMenu() {
  const body = useStore((s) => s.body);
  const register = useStore((s) => s.register);
  const source = useStore((s) => s.source);
  const vibrato = useSing((s) => s.vibrato);
  const songLang = useSing((s) => s.lang);
  const speak = useStore((s) => s.mode === "speak");
  const { text, ipa, california, openInEnglish } = useSpeech();
  const offered = speak && readAsEnglish(text, openInEnglish ? "en" : songLang, ipa);
  const choice = inPlugin ? "default" : voiceChoiceOf(body, register, source, vibrato);
  const { value, options, note } = voiceMenu({ choice, california, offered, speak });
  return <Menu label="Voice" title={note} value={value} options={options} onChange={(v) => pickVoice(v, offered)} />;
}

/** The tall left screen: the face (or the creature) with its overlays. No title: it shows itself. */
function LeftScreen() {
  const mode = useStore((s) => s.mode);
  const threeD = useStore((s) => s.view.threeD);
  const bestiary = mode === "bestiary";
  const Face = threeD ? AnatomyView3D : AnatomyView;
  return (
    <Screen className="left" focus lead={bestiary ? undefined : <BodyControl />} label={bestiary ? "Live creature airway" : "Live vocal tract"} tools={<ViewToggles />}>
      {/* keyed: another view starts afresh, whatever happened to the last one */}
      <ViewBoundary key={bestiary ? "creature" : threeD ? "3d" : "flat"} message={threeD && !bestiary ? "3D could not load. Untick 3D for the flat view." : "This view could not load."}>
        <Suspense fallback={null}>
          {bestiary ? <CreatureView /> : mode === "speak" ? <Face slots={speechSlots} info={speechInfo} overlay={speechWords} /> : mode === "sing" ? <Face info={singInfo} overlay={singWords} /> : mode === "beatbox" ? <Face slots={beatSlots} info={beatInfo} showFormants={false} /> : <Face />}
        </Suspense>
      </ViewBoundary>
      {mode === "beatbox" && <BeatOverlay />}
    </Screen>
  );
}

/** Play's main button: breathe (the voice sounds while it's on), and Whisper beside it. */
function PlayActions() {
  const hold = useStore((s) => s.hold);
  const toggleBreath = useStore((s) => s.toggleBreath);
  const voiced = useStore((s) => s.source.voiced);
  const setSource = useStore((s) => s.setSource);
  return (
    <ActionBar label="Voice" onSpace={() => void toggleBreath()}>
      <PrimaryButton label="Breathe" icon="breath" playing={hold} onClick={() => void toggleBreath()} />
      <Chip on={!voiced} onClick={() => setSource({ voiced: !voiced })}>
        Whisper
      </Chip>
    </ActionBar>
  );
}

function PlayRight() {
  const f0 = useStore((s) => s.source.f0);
  return (
    <div className="right right-play">
      <PlayActions />
      <Screen watch className="s-tube" title="Tube" sub="Glottis to lips">
        <TubeView />
      </Screen>
      <Screen watch className="s-folds" title="Vocal folds" sub="Slowed 100×">
        <Stroboscope />
      </Screen>
      <Screen watch className="s-spec" title="Spectrum">
        <SpectrumView />
      </Screen>
      <Screen className="s-vowels" title="Vowels" sub="F1 / F2">
        <VowelMap />
      </Screen>
      <Screen className="s-voice" title="Voice">
        <VoiceControls />
      </Screen>
      <Screen className="s-keys" title="Keys" sub={`${Math.round(f0)} Hz`} tools={<MidiButton />}>
        <Keys />
      </Screen>
    </div>
  );
}

export function App() {
  const show = showId();
  if (show)
    return (
      <ViewBoundary message="This show could not load.">
        <Suspense fallback={null}>
          <DuetPage id={show} />
        </Suspense>
      </ViewBoundary>
    );
  return <Wall />;
}

function Wall() {
  const mode = useStore((s) => s.mode);
  useEffect(() => {
    // the plugin and the dev server have no deploys
    if (inPlugin || !import.meta.env.PROD) return;
    const id = setTimeout(fetchLateFiles, 1500);
    return () => clearTimeout(id);
  }, []);
  return (
    <div className={`app text-colors mode-${mode}${inPlugin ? " in-plugin" : ""}`}>
      <TopBar />
      <main className={`wall wall-${mode}`}>
        <LeftScreen />
        {mode === "play" ? <PlayRight /> : mode === "speak" ? <SpeakRight /> : mode === "sing" ? <SingRight /> : mode === "beatbox" ? <BeatboxRight /> : <BestiaryRight />}
      </main>
      {inPlugin && <ResizeGrip />}
    </div>
  );
}
