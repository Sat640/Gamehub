import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toast } from "./toast";

export interface Track {
  path: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
}

export interface LocalState {
  index: number | null;
  track: Track | null;
  playing: boolean;
  position: number;
  duration: number;
  volume: number;
  cover: string | null;
  error: string | null;
  scanning: boolean;
  trackCount: number;
}

export interface SpotifyState {
  connected: boolean;
  loggingIn: boolean;
  playing: boolean;
  title: string | null;
  artist: string | null;
  album: string | null;
  cover: string | null;
  progressMs: number;
  durationMs: number;
  device: string | null;
  error: string | null;
}

const report = (p: Promise<unknown>) => p.catch((e) => toast(String(e), "error"));

export const local = {
  state: () => invoke<LocalState>("local_get_state"),
  playlist: () => invoke<Track[]>("local_get_playlist"),
  setFolder: (folder: string) => report(invoke("local_set_folder", { folder })),
  rescan: () => report(invoke("local_rescan")),
  play: (index: number) => report(invoke("local_control", { action: "play", index })),
  toggle: () => report(invoke("local_control", { action: "toggle" })),
  next: () => report(invoke("local_control", { action: "next" })),
  prev: () => report(invoke("local_control", { action: "prev" })),
  seek: (value: number) => report(invoke("local_control", { action: "seek", value })),
  volume: (value: number) => report(invoke("local_control", { action: "volume", value })),
  stop: () => report(invoke("local_control", { action: "stop" })),
};

export const spotify = {
  state: () => invoke<SpotifyState>("spotify_get_state"),
  login: () => report(invoke("spotify_login")),
  cancelLogin: () => invoke("spotify_cancel_login"),
  logout: () => invoke("spotify_logout"),
  control: (action: "play" | "pause" | "next" | "previous") => report(invoke("spotify_control", { action })),
};

export function useLocalPlayer() {
  const [state, setState] = useState<LocalState | null>(null);
  useEffect(() => {
    local.state().then(setState);
    const un = listen<LocalState>("local-player", (e) => setState(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);
  return state;
}

export function usePlaylist() {
  const [tracks, setTracks] = useState<Track[]>([]);
  useEffect(() => {
    const load = () => local.playlist().then(setTracks);
    load();
    const un = listen("local-playlist", load);
    return () => {
      un.then((f) => f());
    };
  }, []);
  return tracks;
}

/** Spotify-Zustand. Der Fortschritt läuft zwischen zwei Abfragen lokal weiter. */
export function useSpotify() {
  const [state, setState] = useState<SpotifyState | null>(null);
  const [stamp, setStamp] = useState(Date.now());
  const [, tick] = useState(0);
  useEffect(() => {
    const set = (s: SpotifyState) => {
      setState(s);
      setStamp(Date.now());
    };
    spotify.state().then(set);
    const un = listen<SpotifyState>("spotify-state", (e) => set(e.payload));
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => {
      un.then((f) => f());
      clearInterval(t);
    };
  }, []);
  if (!state) return null;
  const progressMs = state.playing ? Math.min(state.progressMs + (Date.now() - stamp), state.durationMs) : state.progressMs;
  return { ...state, progressMs };
}

/** Was gerade im Mini-Player angezeigt wird: lokaler Player hat Vorrang, wenn er ein Lied geladen hat. */
export interface NowPlaying {
  source: "local" | "spotify" | "youtube" | "system";
  title: string;
  artist: string;
  cover: string | null;
  coverIsUrl: boolean;
  playing: boolean;
  position: number;
  duration: number;
  volume: number | null;
  toggle: () => void;
  next: () => void;
  prev: () => void;
  seek: ((s: number) => void) | null;
  setVolume: ((v: number) => void) | null;
}

export function useNowPlaying(): NowPlaying | null {
  const l = useLocalPlayer();
  const s = useSpotify();
  const localActive = l?.track && (l.playing || !s?.playing);
  if (l?.track && localActive) {
    return {
      source: "local",
      title: l.track.title,
      artist: l.track.artist || l.track.album,
      cover: l.cover,
      coverIsUrl: false,
      playing: l.playing,
      position: l.position,
      duration: l.duration,
      volume: l.volume,
      toggle: local.toggle,
      next: local.next,
      prev: local.prev,
      seek: local.seek,
      setVolume: local.volume,
    };
  }
  if (s?.connected && s.title) {
    return {
      source: "spotify",
      title: s.title,
      artist: s.artist ?? "",
      cover: s.cover,
      coverIsUrl: true,
      playing: s.playing,
      position: s.progressMs / 1000,
      duration: s.durationMs / 1000,
      volume: null,
      toggle: () => spotify.control(s.playing ? "pause" : "play"),
      next: () => spotify.control("next"),
      prev: () => spotify.control("previous"),
      seek: null,
      setVolume: null,
    };
  }
  return null;
}

export function formatTime(sec: number) {
  if (!isFinite(sec) || sec < 0) sec = 0;
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}
