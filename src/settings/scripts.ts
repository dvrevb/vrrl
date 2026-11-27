// What Settings tells people about running script items.

import type { Item } from "../shared/types";

/**
 * Whether PowerShell's execution policy may stop the item: a script file run
 * by Windows PowerShell, whose default policy blocks every .ps1 file.
 * PowerShell 7 allows local scripts by default, and cmd and the Unix shells
 * have no such policy.
 */
export function mayBeBlockedByPolicy(item: Item): boolean {
  return item.type === "script" && item.shell === "powershell" && item.file !== undefined;
}

/** The command that lets the current user's own scripts run. vrrl never runs it. */
export const ALLOW_LOCAL_SCRIPTS = "Set-ExecutionPolicy -Scope CurrentUser RemoteSigned";
