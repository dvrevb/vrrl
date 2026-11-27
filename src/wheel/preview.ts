// Browser preview only (never inside Tauri): replay an open position,
// pointer moves and keys from the URL so a wheel state can be screenshotted.
//
//   /?at=400,300&moves=400,200;420,120&keys=ArrowRight&bg=%23ffffff
//
// Each move is followed by enough simulated time for sub-wheels to open.
// `vault=missing|locked|unlocked|unreadable` sets the pretend vault (locked
// by default); choosing a password with a key then shows what it does.

import type { Point, VaultState } from "../shared/types";

export interface PreviewScript {
  at: Point | null;
  moves: Point[];
  keys: string[];
  background: string | null;
  vault: VaultState | null;
}

const VAULT_STATES = new Set(["missing", "locked", "unlocked", "unreadable"]);

export function readPreviewScript(search: string): PreviewScript {
  const params = new URLSearchParams(search);
  const vault = params.get("vault");
  return {
    at: parsePoint(params.get("at")),
    moves: (params.get("moves") ?? "")
      .split(";")
      .map(parsePoint)
      .filter((p): p is Point => p !== null),
    keys: (params.get("keys") ?? "").split(",").filter((k) => k.length > 0),
    background: params.get("bg"),
    vault: vault && VAULT_STATES.has(vault) ? (vault as VaultState) : null,
  };
}

function parsePoint(text: string | null): Point | null {
  const parts = text?.split(",").map(Number);
  if (!parts || parts.length !== 2 || parts.some((n) => !Number.isFinite(n))) return null;
  return { x: parts[0]!, y: parts[1]! };
}
