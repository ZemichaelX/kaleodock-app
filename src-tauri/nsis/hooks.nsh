; Kaleo Dock installer hooks. The rule: whatever the installer or uninstaller
; does, the Windows taskbar is back before files are touched.

!macro KALEO_STOP_AND_RESTORE_TASKBAR
  ; Ask a running dock to quit cleanly. It restores the taskbar itself.
  IfFileExists "$INSTDIR\kaleo-dock.exe" 0 +4
    nsExec::Exec '"$INSTDIR\kaleo-dock.exe" --quit'
    Pop $0
    Sleep 1500
  ; Make sure it is gone, then restore again (idempotent) and stop the
  ; watchdog so its file can be replaced or removed.
  nsExec::Exec 'taskkill /F /IM kaleo-dock.exe'
  Pop $0
  IfFileExists "$INSTDIR\kaleo-watchdog.exe" 0 +3
    nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --restore'
    Pop $0
  nsExec::Exec 'taskkill /F /IM kaleo-watchdog.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Updates keep settings. A real uninstall removes everything we created:
  ; settings, logs, the WebView2 profile and the sign-in safety net.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "KaleoDockTaskbarRestore"
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\KaleoDock"
  ${EndIf}
!macroend
