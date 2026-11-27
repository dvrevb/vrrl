// Names Settings shows for the model's values.

import type { ItemType, Os, Shell, SystemAction } from "../shared/types";

export const OS_ORDER: Os[] = ["windows", "macos", "linux"];

export const OS_NAMES: Record<Os, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
};

export const TYPE_NAMES: Record<ItemType, string> = {
  group: "Group",
  website: "Website",
  app: "App",
  path: "File or folder",
  script: "Script",
  snippet: "Snippet",
  system: "System action",
  password: "Password",
};

export const SHELL_NAMES: Record<Shell, string> = {
  powershell: "Windows PowerShell",
  pwsh: "PowerShell 7 (pwsh)",
  cmd: "Command Prompt (cmd)",
  sh: "sh",
  bash: "bash",
  zsh: "zsh",
};

export const ACTION_NAMES: Record<SystemAction, string> = {
  lock: "Lock",
  sleep: "Sleep",
  restart: "Restart",
  shutdown: "Shut down",
  playPause: "Play or pause",
  nextTrack: "Next track",
  previousTrack: "Previous track",
  mute: "Mute",
  volumeUp: "Volume up",
  volumeDown: "Volume down",
  screenshot: "Screenshot",
  showDesktop: "Show desktop",
  taskManager: "Task manager",
  emptyTrash: "Empty trash",
  toggleDarkMode: "Dark mode",
};
