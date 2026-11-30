; Added to Tauri's NSIS installer by tauri.windows.conf.json.

; Tauri's uninstaller removes the "Start at sign-in" value under Run, but
; not Windows' on/off state for it under StartupApproved. Left behind, an
; "off" there would keep a later install from starting at sign-in. An
; update (/UPDATE) keeps it, as Tauri keeps the Run value.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "vrrl"
  ${EndIf}
!macroend
