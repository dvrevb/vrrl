import type { GroupItem, Item, PlatformInfo, SystemAction } from "./types";

const ALL_ACTIONS: SystemAction[] = [
  "lock",
  "sleep",
  "restart",
  "shutdown",
  "playPause",
  "nextTrack",
  "previousTrack",
  "mute",
  "volumeUp",
  "volumeDown",
  "screenshot",
  "showDesktop",
  "taskManager",
  "emptyTrash",
  "toggleDarkMode",
];

/** Used by `api.ts` when the page runs outside Tauri (browser preview). */
export const fixturePlatformInfo: PlatformInfo = {
  os: "windows",
  session: null,
  hotkeyMode: "native",
  hotkey: "Ctrl+Alt+Space",
  defaultHotkey: "Ctrl+Alt+Space",
  features: {
    cursorPosition: true,
    focusRestore: true,
    mouseHold: true,
    paste: true,
  },
  modifierLabels: { ctrl: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win", joiner: "+" },
  pasteKey: "Ctrl+V",
  appPickerLabel: "Start menu apps",
  shells: ["powershell", "pwsh", "cmd"],
  systemActions: ALL_ACTIONS,
};

/** Where the browser preview pretends config.json lives. */
export const fixtureConfigPath = "C:\\Users\\you\\AppData\\Roaming\\com.vrrl.launcher\\config.json";

const group = (
  id: string,
  label: string,
  icon: string | undefined,
  children: Item[],
): GroupItem => ({ type: "group", id, label, icon, children });

const site = (id: string, label: string, url: string): Item => ({
  type: "website",
  id: `websites/${id}`,
  label,
  url,
});

const action = (id: string, label: string, act: SystemAction): Item => ({
  type: "system",
  id,
  label,
  action: act,
});

/**
 * Preview tree. It covers more states than the default tree: password
 * cartridges, a group that spins (12 items), an empty group, and an item
 * meant for another system.
 */
export const fixtureTree: GroupItem = group("root", "vrrl", undefined, [
  group("passwords", "Passwords", "key", [
    { type: "password", id: "passwords/bank", label: "Bank", username: "me", secretRef: "r1" },
    { type: "password", id: "passwords/router", label: "Router admin", secretRef: "r2" },
  ]),
  group("websites", "Websites", "globe", [
    site("github", "GitHub", "https://github.com"),
    site("stackoverflow", "Stack Overflow", "https://stackoverflow.com"),
    site("mdn", "MDN Web Docs", "https://developer.mozilla.org"),
    site("youtube", "YouTube", "https://www.youtube.com"),
    site("wikipedia", "Wikipedia", "https://www.wikipedia.org"),
    site("gmail", "Gmail", "https://mail.google.com"),
    site("maps", "Google Maps", "https://www.google.com/maps"),
    site("translate", "Google Translate", "https://translate.google.com"),
    site("reddit", "Reddit", "https://www.reddit.com"),
    site("hn", "Hacker News", "https://news.ycombinator.com"),
    site("crates", "crates.io", "https://crates.io"),
    site("npm", "npm", "https://www.npmjs.com"),
  ]),
  group("apps", "Apps", "apps", [
    { type: "app", id: "apps/code", label: "Visual Studio Code", path: "code.exe" },
    { type: "app", id: "apps/terminal", label: "Terminal", path: "wt.exe", icon: "terminal" },
    { type: "app", id: "apps/notepad", label: "Notepad", path: "notepad.exe" },
    {
      type: "app",
      id: "apps/finder",
      label: "Finder",
      path: "/System/Library/CoreServices/Finder.app",
      platforms: ["macos"],
    },
  ]),
  group("snippets", "Snippets", "clipboard", [
    { type: "snippet", id: "snippets/shrug", label: "Shrug", text: "¯\\_(ツ)_/¯", mode: "paste" },
    { type: "snippet", id: "snippets/em-dash", label: "Em dash", text: "—", mode: "paste" },
  ]),
  group("system", "System", "sliders", [
    group("system/media", "Media", "music", [
      action("system/media/play-pause", "Play or pause", "playPause"),
      action("system/media/next", "Next track", "nextTrack"),
      action("system/media/previous", "Previous track", "previousTrack"),
      action("system/media/mute", "Mute", "mute"),
      action("system/media/volume-up", "Volume up", "volumeUp"),
      action("system/media/volume-down", "Volume down", "volumeDown"),
    ]),
    group("system/power", "Power", "power", [
      action("system/power/lock", "Lock", "lock"),
      action("system/power/sleep", "Sleep", "sleep"),
      action("system/power/restart", "Restart", "restart"),
      action("system/power/shutdown", "Shut down", "shutdown"),
    ]),
    action("system/screenshot", "Screenshot", "screenshot"),
    action("system/show-desktop", "Show desktop", "showDesktop"),
    action("system/task-manager", "Task manager", "taskManager"),
    action("system/empty-trash", "Empty trash", "emptyTrash"),
    action("system/dark-mode", "Dark mode", "toggleDarkMode"),
  ]),
  group("files", "Files", "folder", [
    { type: "path", id: "files/home", label: "Home", path: "~", icon: "home" },
    { type: "path", id: "files/documents", label: "Documents", path: "~/Documents", icon: "document" },
    { type: "path", id: "files/downloads", label: "Downloads", path: "~/Downloads", icon: "download" },
    group("files/scripts", "Scripts", "terminal", []),
  ]),
]);
