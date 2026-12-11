import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Action, AppMeta, MinigameRecords, Tab, UiSnapshot, UpdateState } from "./types";
import {
  DEFAULT_META,
  getAppMeta,
  getSnapshot,
  listenSnapshots,
  loadMinigameRecords,
  refreshWindowEffect,
  sanitizeError,
  saveMinigameRecords,
  sendAction,
  windowIsMinimized,
  windowIsVisible,
  windowStartResize,
} from "./lib/api";
import { Backdrop } from "./components/Backdrop";
import { Snow } from "./components/Snow";
import { Sidebar } from "./components/Sidebar";
import { Titlebar } from "./components/Titlebar";
import { MinigamesModal } from "./components/Minigames";
import {
  ANNOUNCEMENT,
  AnnouncementModal,
  UpdateInstallingModal,
  UpdateReadyModal,
} from "./components/Modals";
import { HomePage } from "./pages/Home";
import { ServersPage } from "./pages/Servers";
import { ZapretPage } from "./pages/Zapret";
import { TrafficPage } from "./pages/Traffic";
import { LogsPage } from "./pages/Logs";
import { UpdatesPage } from "./pages/Updates";
import { SettingsPage } from "./pages/Settings";

const RESIZE_EDGES: Array<[string, string]> = [
  ["n", "resize-n"],
  ["s", "resize-s"],
  ["e", "resize-e"],
  ["w", "resize-w"],
  ["ne", "resize-ne"],
  ["nw", "resize-nw"],
  ["se", "resize-se"],
  ["sw", "resize-sw"],
];

const RESIZE_DIRECTIONS: Record<string, string> = {
  n: "North",
  s: "South",
  e: "East",
  w: "West",
  ne: "NorthEast",
  nw: "NorthWest",
  se: "SouthEast",
  sw: "SouthWest",
};

const PLAYABLE_GAMES = ["blast", "snake", "calc"] as const;

function useRenderPause(): boolean {
  const [paused, setPaused] = useState(() => document.hidden);
  useEffect(() => {
    let alive = true;
    let traySleeping = false;
    let unlistenTray: (() => void) | null = null;

    const applySleep = (sleeping: boolean) => {
      document.documentElement.classList.toggle("tray-sleeping", sleeping);
      if (alive) setPaused(sleeping);
    };

    const update = async () => {
      if (traySleeping || document.hidden) {
        applySleep(true);
        return;
      }
      const [visible, minimized] = await Promise.all([
        windowIsVisible().catch(() => true),
        windowIsMinimized().catch(() => false),
      ]);
      applySleep(!visible || minimized);
    };

    const onVisibility = () => {
      if (document.hidden) {
        applySleep(true);
      } else {
        void update();
      }
    };

    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("focus", onVisibility);
    const timer = window.setInterval(() => void update(), 1000);
    void update();

    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      import("@tauri-apps/api/event")
        .then(({ listen }) =>
          listen<boolean>("app://tray-sleep", (event) => {
            traySleeping = Boolean(event.payload);
            applySleep(traySleeping || document.hidden);
          }),
        )
        .then((unlisten) => {
          if (alive) {
            unlistenTray = unlisten;
          } else {
            unlisten();
          }
        })
        .catch(() => {});
    }

    return () => {
      alive = false;
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("focus", onVisibility);
      window.clearInterval(timer);
      if (unlistenTray) unlistenTray();
    };
  }, []);
  return paused;
}

export default function App() {
  const [snapshot, setSnapshot] = useState<UiSnapshot | null>(null);
  const [meta, setMeta] = useState<AppMeta>(DEFAULT_META);
  const [tab, setTab] = useState<Tab>("home");
  const [error, setError] = useState<string | null>(null);
  const [announcementOpen, setAnnouncementOpen] = useState(false);
  const [records, setRecords] = useState<MinigameRecords>({ block_blast_best: 0, snake_best: 0 });
  const [launcherOpen, setLauncherOpen] = useState(false);
  const [game, setGame] = useState<(typeof PLAYABLE_GAMES)[number] | null>(null);
  const [snowReset, setSnowReset] = useState(0);
  const [dismissedUpdate, setDismissedUpdate] = useState<string | null>(null);
  const [tabKey, setTabKey] = useState(0);
  const paused = useRenderPause();
  const recordsLoaded = useRef(false);
  const lastDark = useRef<boolean | null>(null);
  const seenAnnouncement = useRef<string | null>(null);

  const act = useCallback((action: Action) => {
    void sendAction(action).catch((err) => {
      console.error("core action failed", action, err);
      setError(sanitizeError(err));
    });
  }, []);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | null = null;
    (async () => {
      try {
        const [initial, appMeta] = await Promise.all([getSnapshot(), getAppMeta()]);
        if (!alive) return;
        setSnapshot(initial);
        setMeta(appMeta);
        seenAnnouncement.current = initial.settings.seen_announcement_id;
        setAnnouncementOpen(initial.settings.seen_announcement_id !== ANNOUNCEMENT.id);
        const stop = await listenSnapshots((next) => {
          if (alive) setSnapshot(next);
        });
        if (!alive) {
          stop();
        } else {
          unlisten = stop;
        }
      } catch (err) {
        if (alive) setError(sanitizeError(err));
      }
    })();
    return () => {
      alive = false;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (recordsLoaded.current) return;
    recordsLoaded.current = true;
    void loadMinigameRecords()
      .then((loaded) => setRecords(loaded))
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!snapshot) return;
    const dark = snapshot.settings.dark_mode;
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    document.documentElement.style.colorScheme = dark ? "dark" : "light";
    if (lastDark.current !== dark) {
      lastDark.current = dark;
      void refreshWindowEffect(dark).catch(() => undefined);
    }
  }, [snapshot]);

  useEffect(() => {
    if (!snapshot) return;
    const seen = snapshot.settings.seen_announcement_id;
    if (seen !== seenAnnouncement.current) {
      seenAnnouncement.current = seen;
      if (seen === ANNOUNCEMENT.id) setAnnouncementOpen(false);
    }
  }, [snapshot]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const typing =
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable);
      if (typing || event.key !== "Escape") return;
      if (game) setGame(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [game]);

  const navigate = useCallback((next: Tab) => {
    setTab((prev) => {
      if (prev !== next) setTabKey((k) => k + 1);
      return next;
    });
  }, []);

  const updateRecords = useCallback((next: MinigameRecords) => {
    setRecords(next);
    void saveMinigameRecords(next).catch(() => undefined);
  }, []);

  const closeAnnouncement = useCallback(() => {
    setAnnouncementOpen(false);
    act({ MarkAnnouncementRead: ANNOUNCEMENT.id });
  }, [act]);

  const clearSnow = useCallback(() => {
    setSnowReset((v) => v + 1);
  }, []);

  const unreadAnnouncement = snapshot
    ? snapshot.settings.seen_announcement_id !== ANNOUNCEMENT.id
    : false;

  const downloaded = useMemo(() => {
    if (!snapshot) return null;
    const state = snapshot.update_state;
    if (typeof state === "object" && "Downloaded" in state) return state;
    return null;
  }, [snapshot]);

  const installing = useMemo(() => {
    if (!snapshot) return null;
    const state = snapshot.update_state;
    if (typeof state === "object" && "Installing" in state) return state;
    return null;
  }, [snapshot]);

  useEffect(() => {
    if (!downloaded) return;
    if (dismissedUpdate !== downloaded.Downloaded.tag) {
      setDismissedUpdate(null);
    }
  }, [downloaded, dismissedUpdate]);

  if (!snapshot) {
    return (
      <div className="app-root grid place-items-center">
        <Backdrop
          dark
          preset="SpotifyWrapped"
          intensity={85}
          animated
          connection="Disconnected"
          paused={paused}
        />
        <div className="relative z-20 flex flex-col items-center gap-3">
          <div className="w-12 h-12 rounded-[14px] grid place-items-center" style={{ background: "var(--logo-tile)" }}>
            <span className="font-display text-[18px]">R</span>
          </div>
          <div className="font-mono text-[11.5px]" style={{ color: "var(--text-muted)" }}>
            Запуск ядра Remontyash Relay…
          </div>
        </div>
      </div>
    );
  }

  const settings = snapshot.settings;

  const page = (() => {
    switch (tab) {
      case "home":
        return (
          <HomePage
            snapshot={snapshot}
            meta={meta}
            act={act}
            navigate={navigate}
            records={records}
            onRecords={updateRecords}
            launcherOpen={launcherOpen}
            onLauncherToggle={setLauncherOpen}
            onOpenGame={(g) => setGame(g)}
            paused={paused}
          />
        );
      case "servers":
        return <ServersPage snapshot={snapshot} meta={meta} act={act} navigate={navigate} />;
      case "zapret":
        return <ZapretPage snapshot={snapshot} meta={meta} act={act} navigate={navigate} />;
      case "traffic":
        return <TrafficPage snapshot={snapshot} meta={meta} act={act} navigate={navigate} />;
      case "logs":
        return <LogsPage snapshot={snapshot} meta={meta} act={act} navigate={navigate} />;
      case "updates":
        return <UpdatesPage snapshot={snapshot} meta={meta} act={act} navigate={navigate} />;
      case "settings":
        return (
          <SettingsPage
            snapshot={snapshot}
            meta={meta}
            act={act}
            navigate={navigate}
            onClearSnow={clearSnow}
          />
        );
      default:
        return null;
    }
  })();

  return (
    <div className="app-root">
      <Backdrop
        dark={settings.dark_mode}
        preset={settings.backdrop_preset}
        intensity={settings.backdrop_intensity}
        animated={settings.backdrop_animated}
        connection={snapshot.connection}
        paused={paused}
      />
      <Snow
        enabled={settings.snow_enabled}
        dark={settings.dark_mode}
        paused={paused}
        resetToken={snowReset}
      />

      <div className="shell">
        <Sidebar tab={tab} onNavigate={navigate} updateState={snapshot.update_state} />
        <div className="main-area">
          <Titlebar
            settings={settings}
            subscriptions={snapshot.subscriptions}
            unread={unreadAnnouncement}
            onToggleTheme={() => act({ SetDarkMode: !settings.dark_mode })}
            onOpenAnnouncement={() => setAnnouncementOpen(true)}
            onNavigate={navigate}
          />
          <main className="page-shell" key={tabKey}>
            {page}
          </main>
        </div>
      </div>

      {RESIZE_EDGES.map(([edge, cls]) => (
        <div
          key={edge}
          className={`resize-handle ${cls}`}
          onPointerDown={(event) => {
            if (event.button !== 0) return;
            event.preventDefault();
            void windowStartResize(RESIZE_DIRECTIONS[edge]);
          }}
        />
      ))}

      <MinigamesModal
        open={game !== null}
        onClose={() => setGame(null)}
        records={records}
        onRecords={updateRecords}
      />

      {announcementOpen ? <AnnouncementModal onClose={closeAnnouncement} /> : null}

      {downloaded && dismissedUpdate !== downloaded.Downloaded.tag ? (
        <UpdateReadyModal
          state={downloaded}
          version={meta.version}
          onInstall={() => {
            act("InstallDownloadedUpdate");
            setDismissedUpdate(downloaded.Downloaded.tag);
          }}
          onLater={() => setDismissedUpdate(downloaded.Downloaded.tag)}
        />
      ) : null}

      {installing ? <UpdateInstallingModal state={installing} /> : null}

      {error ? (
        <div className="fixed bottom-3 left-1/2 -translate-x-1/2 z-[140]">
          <button
            type="button"
            className="btn btn-glass h-[30px] text-[11px]"
            style={{ color: "var(--warn)" }}
            onClick={() => setError(null)}
            title={error}
          >
            Ошибка: {error.slice(0, 90)}
          </button>
        </div>
      ) : null}
    </div>
  );
}

export type { UpdateState };
