import type { GroupItem, InstalledApp, Item, PlatformInfo, Settings, SystemAction, VaultStatus } from "./types";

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

/** The defaults, as `Settings::default()` in core/config.rs. */
export const fixtureSettings: Settings = {
  hotkey: null,
  restoreClipboard: true,
  clipboardClearSeconds: 20,
  vaultLockMinutes: 15,
  mouseButton: null,
  holdMilliseconds: 250,
  pauseInFullscreen: true,
  siteIcons: true,
  clickSound: false,
};

/** The browser preview's vault: locked, holding the fixture tree's passwords. */
export const fixtureVault: { status: VaultStatus; secrets: Record<string, string> } = {
  status: {
    state: "locked",
    stored: [],
    problem: null,
    path: "C:\\Users\\you\\AppData\\Roaming\\com.vrrl.launcher\\vault.bin",
  },
  secrets: { r1: "correct horse battery staple", r2: "admin" },
};

const appsFolder = (id: string) => `shell:AppsFolder\\${id}`;

/** What the browser preview's app picker lists. */
export const fixtureInstalledApps: InstalledApp[] = [
  { name: "Calculator", path: appsFolder("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App") },
  { name: "File Explorer", path: appsFolder("Microsoft.Windows.Explorer") },
  { name: "Firefox", path: appsFolder("308046B0AF4A39CB") },
  { name: "GIMP 2.10.38", path: appsFolder("{6D809377-6AF0-444B-8957-A3773F02200E}\\GIMP 2\\bin\\gimp-2.10.exe") },
  { name: "Notepad", path: appsFolder("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App") },
  { name: "Paint", path: appsFolder("Microsoft.Paint_8wekyb3d8bbwe!App") },
  { name: "Settings", path: appsFolder("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel") },
  { name: "Snipping Tool", path: appsFolder("Microsoft.ScreenSketch_8wekyb3d8bbwe!App") },
  { name: "Spotify", path: appsFolder("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify") },
  { name: "Task Manager", path: appsFolder("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\Taskmgr.exe") },
  { name: "Terminal", path: appsFolder("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App") },
  { name: "Visual Studio Code", path: appsFolder("Microsoft.VisualStudioCode") },
];

const svgIcon = (body: string) =>
  `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${body}</svg>`)}`;

/**
 * Stand-ins for app icons in the browser preview, so its screenshots show
 * full-colour icons the way the app does. Paths without one show the
 * label's first letter.
 */
export const fixtureIcons: Record<string, string> = {
  "code.exe": svgIcon(
    '<rect x="4" y="4" width="56" height="56" rx="12" fill="#1f7fd1"/><path d="M40 14 22 32l18 18M40 14v36" fill="none" stroke="#fff" stroke-width="6" stroke-linejoin="round"/>',
  ),
  "notepad.exe": svgIcon(
    '<rect x="12" y="6" width="40" height="52" rx="5" fill="#e8f1fb" stroke="#4a8fd8" stroke-width="3"/><path d="M20 22h24M20 32h24M20 42h16" stroke="#4a8fd8" stroke-width="3"/>',
  ),
  [appsFolder("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")]: svgIcon(
    '<rect x="10" y="4" width="44" height="56" rx="8" fill="#3b3f45"/><rect x="16" y="10" width="32" height="12" rx="2" fill="#9fd4ff"/><g fill="#e6e6e6"><circle cx="22" cy="32" r="4"/><circle cx="32" cy="32" r="4"/><circle cx="42" cy="32" r="4"/><circle cx="22" cy="44" r="4"/><circle cx="32" cy="44" r="4"/><circle cx="42" cy="44" r="4"/></g>',
  ),
  [appsFolder("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App")]: svgIcon(
    '<rect x="4" y="8" width="56" height="48" rx="8" fill="#2b2b2b"/><path d="m14 24 10 8-10 8M30 42h16" fill="none" stroke="#f2f2f2" stroke-width="4" stroke-linecap="round"/>',
  ),
};

/**
 * Stand-ins for websites' icons in the browser preview, by site. Like real
 * favicons, some are transparent marks and some fill their square. Sites
 * without one show the label's first letter.
 */
export const fixtureSiteIcons: Record<string, string> = {
  "https://github.com": svgIcon(
    '<circle cx="32" cy="32" r="28" fill="#1f2328"/><path d="M22 46c0-6 3-8 5-9-6-1-10-4-10-12 0-3 1-5 3-7-1-2-1-5 0-7 3 0 5 2 7 3h10c2-1 4-3 7-3 1 2 1 5 0 7 2 2 3 4 3 7 0 8-4 11-10 12 2 1 5 3 5 9" fill="#fff"/>',
  ),
  "https://stackoverflow.com": svgIcon(
    '<path d="M14 40v14h32V40" fill="none" stroke="#bcbbbb" stroke-width="5"/><path d="M21 46h18M22 38l17 3M24 29l16 7M29 19l13 11M37 11l9 15" stroke="#f48024" stroke-width="5"/>',
  ),
  "https://www.youtube.com": svgIcon(
    '<rect x="4" y="14" width="56" height="38" rx="11" fill="#ff0000"/><path d="M26 23v20l17-10z" fill="#fff"/>',
  ),
  "https://www.wikipedia.org": svgIcon(
    '<rect x="2" y="2" width="60" height="60" fill="#fff"/><text x="32" y="45" font-family="Georgia, serif" font-size="38" text-anchor="middle" fill="#000">W</text>',
  ),
  "https://www.reddit.com": svgIcon(
    '<circle cx="32" cy="32" r="30" fill="#ff4500"/><ellipse cx="32" cy="37" rx="17" ry="12" fill="#fff"/><circle cx="25" cy="36" r="3" fill="#ff4500"/><circle cx="39" cy="36" r="3" fill="#ff4500"/>',
  ),
  "https://news.ycombinator.com": svgIcon(
    '<rect x="2" y="2" width="60" height="60" fill="#ff6600"/><path d="M20 14l12 20 12-20M32 34v16" fill="none" stroke="#fff" stroke-width="6"/>',
  ),
};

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
    {
      type: "script",
      id: "files/backup",
      label: "Backup",
      shell: "powershell",
      file: "C:\\Scripts\\backup.ps1",
      showWindow: false,
    },
    group("files/scripts", "Scripts", "terminal", []),
  ]),
]);
