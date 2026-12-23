; Kaleo Dock installer hooks. The rule: whatever the installer or uninstaller
; does, the Windows taskbar is back before files are touched.

!macro KALEO_STOP_AND_RESTORE_TASKBAR
  ; Ask a running dock to quit cleanly. It restores the taskbar itself.
  ; (Conditions here, not counted jumps: a plugin call is several
  ; instructions, so a jump over one can land inside it.)
  ${If} ${FileExists} "$INSTDIR\kaleo-dock.exe"
    nsExec::Exec '"$INSTDIR\kaleo-dock.exe" --quit'
    Pop $0
    Sleep 1500
  ${EndIf}
  ; Make sure it is gone, then restore again (idempotent) and stop the
  ; watchdog so its file can be replaced or removed. The restore returns
  ; once the user's Do Not Disturb is back, or after 150 s if Windows
  ; doesn't answer (kaleo-watchdog's QUIET_WAIT_REQUESTED). With nothing to
  ; put back and no switch still waiting on Windows, it returns at once.
  nsExec::Exec 'taskkill /F /IM kaleo-dock.exe'
  Pop $0
  DetailPrint "$(kaleoPuttingBack)"
  ${If} ${FileExists} "$INSTDIR\kaleo-watchdog.exe"
    nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --restore'
    Pop $0
  ${EndIf}
  nsExec::Exec 'taskkill /F /IM kaleo-watchdog.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
!macroend

; Whether this installer runs elevated, from its own token (TokenElevation):
; $0 is 1 if it does, 0 if not. The account type is not enough: with
; Windows' account control off an administrator's programs are all
; elevated. $1 to $4 are kept as they were.
!macro KALEO_IS_ELEVATED
  Push $1
  Push $2
  Push $3
  Push $4
  StrCpy $0 0
  System::Call 'kernel32::GetCurrentProcess() p .r1'
  System::Call 'advapi32::OpenProcessToken(p r1, i 0x0008, *p .r2) i .r3' ; TOKEN_QUERY
  ${If} $3 <> 0
    System::Call 'advapi32::GetTokenInformation(p r2, i 20, *i .r4, i 4, *i .r1) i .r3' ; TokenElevation
    ${If} $3 <> 0
    ${AndIf} $4 <> 0
      StrCpy $0 1
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r2)'
  ${EndIf}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

; Waits while a warm-up started as the desktop user runs, which holds the
; name Local\KaleoDock.WarmUp (src-tauri/src/app.rs): up to 5 s for it to
; appear, then until it goes, 40 s in all (the warm-up gives up by itself
; after 30 s). $0: 1 if it ran and ended, 2 if it still runs, 0 if it never
; appeared. A name another account made can't be opened here, but says it
; exists (access denied). $1 to $4 are kept as they were.
!macro KALEO_WAIT_WARM_UP
  Push $1
  Push $2
  Push $3
  Push $4
  StrCpy $0 0
  StrCpy $2 0
  ${Do}
    System::Call 'kernel32::OpenMutexW(i 0x00100000, i 0, w "Local\KaleoDock.WarmUp") p .r1 ?e'
    Pop $3
    StrCpy $4 0
    ${If} $1 <> 0
      System::Call 'kernel32::CloseHandle(p r1)'
      StrCpy $4 1
    ${ElseIf} $3 = 5
      StrCpy $4 1
    ${EndIf}
    ${If} $4 = 1
      StrCpy $0 2
    ${ElseIf} $0 = 2
      StrCpy $0 1
      ${ExitDo}
    ${ElseIf} $2 >= 5000
      ${ExitDo}
    ${EndIf}
    ${If} $2 >= 40000
      ${ExitDo}
    ${EndIf}
    Sleep 100
    IntOp $2 $2 + 100
  ${Loop}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Create the WebView2 profile now, in a hidden window that touches nothing
  ; else, so the first start is as quick as every later one. It gives up by
  ; itself after 30 s. The status line says what is happening, so the page
  ; never looks stuck.
  ;
  ; If the installer was run as administrator, nothing of Kaleo's runs
  ; elevated: the warm-up is started as the desktop user, through the shell,
  ; so the profile is made for the user who will run the app, and the
  ; installer waits for it. If it can't be started that way, the first
  ; start warms up instead (a slower first start, once). One line in
  ; install.log, beside the program, says which; an install that is not
  ; elevated leaves no such file.
  Delete "$INSTDIR\install.log"
  DetailPrint "$(kaleoGettingReady)"
  !insertmacro KALEO_IS_ELEVATED
  ${If} $0 = 1
    Push $1
    nsis_tauri_utils::RunAsUser "$INSTDIR\kaleo-dock.exe" "--warm-up"
    !insertmacro KALEO_WAIT_WARM_UP
    FileOpen $1 "$INSTDIR\install.log" w
    ${If} $0 = 1
      FileWrite $1 "warm-up run as the desktop user: the installer is elevated$\r$\n"
    ${ElseIf} $0 = 2
      FileWrite $1 "warm-up run as the desktop user, still running when the installer went on: the installer is elevated$\r$\n"
    ${Else}
      DetailPrint "$(kaleoWarmUpSkipped)"
      FileWrite $1 "warm-up skipped: the installer is elevated and could not start it as the desktop user; the first start warms up instead$\r$\n"
    ${EndIf}
    FileClose $1
    Pop $1
  ${Else}
    nsExec::Exec '"$INSTDIR\kaleo-dock.exe" --warm-up'
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ; An update's guard (crates/core/src/update.rs) would put the programs
    ; back. It isn't running unless an update is.
    nsExec::Exec 'taskkill /F /IM kaleo-update-guard.exe'
    Pop $0
  ${EndIf}
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
  ; A real uninstall forgets the accounts the user connected in widgets:
  ; every "KaleoDock/*" entry in Windows Credential Manager. An update keeps
  ; them. It runs here, while kaleo-watchdog.exe is still installed.
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\kaleo-watchdog.exe"
    nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --forget-accounts'
    Pop $0
  ${EndIf}
  ; The installer's one line, if it left one.
  Delete "$INSTDIR\install.log"
  ; A copy a rollback couldn't finish.
  Delete "$INSTDIR\kaleo-dock.back"
  Delete "$INSTDIR\kaleo-watchdog.back"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Updates keep everything. A real uninstall leaves nothing in Windows: the
  ; taskbar is already back and connected accounts are forgotten
  ; (PREUNINSTALL), and this removes
  ; - the sign-in safety net,
  ; - "Start with Windows", and Windows' own note on it if the user turned it
  ;   off in Task Manager (crates/core/src/win/autostart.rs),
  ; - the installer's note of where the app was,
  ; - what the next start rebuilds: the WebView2 profile, the logs and a
  ;   downloaded update.
  ; Settings and the license stay for a reinstall, as files in
  ; %LOCALAPPDATA%\KaleoDock, unless "Also remove my settings" is ticked (or
  ; /DELETEAPPDATA is passed): then the whole folder goes.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "KaleoDockTaskbarRestore"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kaleo Dock"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Kaleo Dock"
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
