; Steamed Potato additions to Tauri's NSIS installer (bundle.windows.nsis.installerHooks).
;
; What Tauri's installer already does, and we rely on:
; - Installs per user to %LOCALAPPDATA%\Steamed Potato (no admin prompt).
; - Asks to close a running Steamed Potato before installing or uninstalling
;   (closes it without asking in passive mode, which auto updates use).
; - On uninstall, removes the HKCU Run value "Steamed Potato" that the app
;   writes for start at sign-in, except during an update. The app writes that
;   value itself on every start; there is no scheduled task (Microsoft Defender
;   quarantined an unsigned build that made one).
;
; What this adds:
; - The app keeps its own files outside the folders Tauri's uninstaller knows
;   about (those are named after the bundle id): settings, pins and tiles in
;   %APPDATA%\SteamedPotato, and the log, Discord sign-in and site icons in
;   %LOCALAPPDATA%\SteamedPotato. They are kept on uninstall and on every
;   update, so a reinstall picks up where the user left off. Only when the
;   user ticks "Delete the application data" on the uninstall page (or passes
;   /DELETEAPPDATA) are they removed too.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\SteamedPotato"
    RmDir /r "$LOCALAPPDATA\SteamedPotato"
  ${EndIf}
!macroend
