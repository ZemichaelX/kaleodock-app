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
  ${If} $UpdateMode <> 1
    ; An update's guard (crates/core/src/update.rs) would put the programs
    ; back. It isn't running unless an update is.
    nsExec::Exec 'taskkill /F /IM kaleo-update-guard.exe'
    Pop $0
  ${EndIf}
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
  ; A copy a rollback couldn't finish.
  Delete "$INSTDIR\kaleo-dock.back"
  Delete "$INSTDIR\kaleo-watchdog.back"
!macroend

; Deletes the tokens of the accounts the user connected to widgets: every
; Windows Credential Manager entry named KaleoDock/... (docs/decisions.md).
!macro KALEO_FORGET_ACCOUNTS
  System::Call 'advapi32::CredEnumerateW(w "KaleoDock/*", i 0, *i .r1, *p .r2) i .r0'
  ${If} $0 <> 0
    StrCpy $3 0
    ${While} $3 < $1
      ; $2 is an array of pointers to CREDENTIALW, which begins with its
      ; flags, type and name.
      IntOp $4 $3 * ${NSIS_PTR_SIZE}
      IntPtrOp $4 $2 + $4
      System::Call '*$4(p .r5)'
      System::Call '*$5(i, i .r6, w .r7)'
      System::Call 'advapi32::CredDeleteW(w r7, i r6, i 0)'
      IntOp $3 $3 + 1
    ${EndWhile}
    System::Call 'advapi32::CredFree(p r2)'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Updates keep everything. A real uninstall leaves nothing in Windows: the
  ; taskbar is already back (PREUNINSTALL), and this removes
  ; - the sign-in safety net,
  ; - "Start with Windows", and Windows' own note on it if the user turned it
  ;   off in Task Manager (crates/core/src/win/autostart.rs),
  ; - the tokens of connected accounts,
  ; - the installer's note of where the app was,
  ; - what the next start rebuilds: the WebView2 profile, the logs and a
  ;   downloaded update.
  ; Settings and the license stay for a reinstall, as plain files in
  ; %LOCALAPPDATA%\KaleoDock, unless "Also remove my settings" is ticked (or
  ; /DELETEAPPDATA is passed): then the whole folder goes.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "KaleoDockTaskbarRestore"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kaleo Dock"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Kaleo Dock"
    !insertmacro KALEO_FORGET_ACCOUNTS
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    SetShellVarContext current
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$LOCALAPPDATA\KaleoDock"
    ${Else}
      RMDir /r "$LOCALAPPDATA\KaleoDock\WebView2"
      RMDir /r "$LOCALAPPDATA\KaleoDock\logs"
      RMDir /r "$LOCALAPPDATA\KaleoDock\update"
    ${EndIf}
  ${EndIf}
!macroend
