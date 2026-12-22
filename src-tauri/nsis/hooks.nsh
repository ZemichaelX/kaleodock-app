; Kaleo Dock installer hooks. The rule: whatever the installer or uninstaller
; does, the Windows taskbar is back before files are touched.

!macro KALEO_STOP_AND_RESTORE_TASKBAR
  ; Ask a running dock to quit cleanly. It restores the taskbar itself.
  IfFileExists "$INSTDIR\kaleo-dock.exe" 0 +4
    nsExec::Exec '"$INSTDIR\kaleo-dock.exe" --quit'
    Pop $0
    Sleep 1500
  ; Make sure it is gone, then restore again (idempotent) and stop the
  ; watchdog so its file can be replaced or removed. The restore returns
  ; once the user's Do Not Disturb is back, or after 150 s if Windows
  ; doesn't answer (kaleo-watchdog's QUIET_WAIT_REQUESTED). With nothing to
  ; put back and no switch still waiting on Windows, it returns at once.
  nsExec::Exec 'taskkill /F /IM kaleo-dock.exe'
  Pop $0
  DetailPrint "$(kaleoPuttingBack)"
  IfFileExists "$INSTDIR\kaleo-watchdog.exe" 0 +3
    nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --restore'
    Pop $0
  nsExec::Exec 'taskkill /F /IM kaleo-watchdog.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Create the WebView2 profile now, in a hidden window that touches nothing
  ; else, so the first start is as quick as every later one. It gives up by
  ; itself after 30 s. The status line says what is happening, so the page
  ; never looks stuck.
  DetailPrint "$(kaleoGettingReady)"
  nsExec::Exec '"$INSTDIR\kaleo-dock.exe" --warm-up'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
  ; A real uninstall forgets the accounts the user connected in widgets:
  ; every "KaleoDock/*" entry in Windows Credential Manager. An update keeps
  ; them. It runs here, while kaleo-watchdog.exe is still installed.
  ${If} $UpdateMode <> 1
    IfFileExists "$INSTDIR\kaleo-watchdog.exe" 0 +3
      nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --forget-accounts'
      Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Updates keep everything. A real uninstall removes the sign-in safety net
  ; (the taskbar is already back, see PREUNINSTALL), "Start with Windows"
  ; (and Windows' own note on it, if the user turned it off in Task
  ; Manager; crates/core/src/win/autostart.rs) and what is rebuilt on
  ; the next start: the WebView2 profile, the logs and a downloaded update
  ; (crates/core/src/update.rs). Settings stay, so a
  ; reinstall remembers them, unless "Also remove my settings" is ticked
  ; (or /DELETEAPPDATA is passed): then the whole data folder goes.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "KaleoDockTaskbarRestore"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kaleo Dock"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Kaleo Dock"
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\KaleoDock\update"
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$LOCALAPPDATA\KaleoDock"
    ${Else}
      RMDir /r "$LOCALAPPDATA\KaleoDock\WebView2"
      RMDir /r "$LOCALAPPDATA\KaleoDock\logs"
    ${EndIf}
  ${EndIf}
!macroend
