; Kaleo Dock installer hooks. The rule: whatever the installer or uninstaller
; does, the Windows taskbar is back before files are touched.

; 1 once a restore here failed twice: the taskbar was not seen on screen.
; The uninstaller then keeps what the sign-in safety net runs
; (kaleo-watchdog.exe), the net itself and the journal it reads.
Var KaleoTaskbarNotSeen

; PROCESSENTRY32W: its size, and where the program's name is in it.
!if ${NSIS_PTR_SIZE} > 4
  !define KALEO_ENTRY_SIZE 568
  !define KALEO_ENTRY_NAME 44
!else
  !define KALEO_ENTRY_SIZE 556
  !define KALEO_ENTRY_NAME 36
!endif

!macro KALEO_END_FUNCTIONS UN
; Takes a process handle and gives the account it runs as, as text (a SID),
; or "" if Windows doesn't say.
Function ${UN}KaleoAccountOf
  Exch $0
  Push $1
  Push $2
  Push $3
  System::Call 'advapi32::OpenProcessToken(p r0, i 0x0008, *p .r1) i .r2' ; TOKEN_QUERY
  StrCpy $0 ""
  ${If} $2 <> 0
    System::Alloc 256
    Pop $2
    System::Call 'advapi32::GetTokenInformation(p r1, i 1, p r2, i 256, *i) i .r3' ; TokenUser
    ${If} $3 <> 0
      System::Call '*$2(p .r3)'
      System::Call 'advapi32::ConvertSidToStringSidW(p r3, *p .r3) i .s'
      Pop $0
      ${If} $0 <> 0
        ; lstrcpynW stops where the text ends. '*$3(&w1024 .r0)' would
        ; copy 2048 bytes whatever is there, out of a block of about 100:
        ; now and then that ran into memory that can't be read, and the
        ; installer was gone without a word, before it copied a file.
        System::Call 'kernel32::lstrcpynW(w .r0, p r3, i ${NSIS_MAX_STRLEN})'
        System::Call 'kernel32::LocalFree(p r3)'
      ${Else}
        StrCpy $0 ""
      ${EndIf}
    ${EndIf}
    System::Free $2
    System::Call 'kernel32::CloseHandle(p r1)'
  ${EndIf}
  Pop $3
  Pop $2
  Pop $1
  Exch $0
FunctionEnd

; Takes a program's file name and ends every process of that name that runs
; in this Windows session as this account, and no other: an installer run as
; administrator could end Kaleo for everyone signed in on the PC, and their
; watchdogs with it, which leaves them without a taskbar (KD-176). Waits
; for each to be gone. Gives how many are left: ones that couldn't be ended,
; and ones in this session whose account Windows doesn't say.
Function ${UN}KaleoEndOurs
  Exch $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  System::Call 'kernel32::GetCurrentProcessId() i .r1'
  System::Call 'kernel32::ProcessIdToSessionId(i r1, *i .r1)'
  System::Call 'kernel32::GetCurrentProcess() p .s'
  Call ${UN}KaleoAccountOf
  Pop $2
  StrCpy $8 0
  System::Call 'kernel32::CreateToolhelp32Snapshot(i 2, i 0) p .r3' ; TH32CS_SNAPPROCESS
  System::Alloc ${KALEO_ENTRY_SIZE}
  Pop $4
  System::Call '*$4(i ${KALEO_ENTRY_SIZE})'
  System::Call 'kernel32::Process32FirstW(p r3, p r4) i .r5'
  ${DoWhile} $5 <> 0
    IntPtrOp $6 $4 + ${KALEO_ENTRY_NAME}
    System::Call '*$6(&w260 .r6)'
    ${If} $6 == $0
      System::Call '*$4(i, i, i .r5)'
      StrCpy $6 -1
      System::Call 'kernel32::ProcessIdToSessionId(i r5, *i .r6)'
      ${If} $6 = $1
        ; SYNCHRONIZE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE;
        ; without the last, only whose it is can be asked.
        System::Call 'kernel32::OpenProcess(i 0x101001, i 0, i r5) p .r6'
        ${If} $6 P= 0
          System::Call 'kernel32::OpenProcess(i 0x1000, i 0, i r5) p .r6'
        ${EndIf}
        Push $6
        Call ${UN}KaleoAccountOf
        Pop $7
        ${If} $7 == ""
          IntOp $8 $8 + 1
        ${ElseIf} $7 == $2
          System::Call 'kernel32::TerminateProcess(p r6, i 1)'
          System::Call 'kernel32::WaitForSingleObject(p r6, i 10000) i .r7'
          ${If} $7 <> 0
            IntOp $8 $8 + 1
          ${EndIf}
        ${EndIf}
        ${If} $6 P<> 0
          System::Call 'kernel32::CloseHandle(p r6)'
        ${EndIf}
      ${EndIf}
    ${EndIf}
    System::Call 'kernel32::Process32NextW(p r3, p r4) i .r5'
  ${Loop}
  System::Free $4
  System::Call 'kernel32::CloseHandle(p r3)'
  StrCpy $0 $8
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Exch $0
FunctionEnd
!macroend
!insertmacro KALEO_END_FUNCTIONS ""
!insertmacro KALEO_END_FUNCTIONS "un."

; $0: how many of `program` are left, for this account in this session.
!macro KALEO_END_OURS PROGRAM
  Push "${PROGRAM}"
  !ifdef __UNINSTALL__
    Call un.KaleoEndOurs
  !else
    Call KaleoEndOurs
  !endif
  Pop $0
!macroend

; 1 while a dock may still run for this account after it was asked to quit
; and ended: its watchdog is then the one that brings the taskbar back.
Var KaleoDockLeft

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
  ; once the user's Do Not Disturb and wallpaper are back, or after 150 s
  ; if Windows doesn't answer (kaleo-watchdog's REST_WAIT_REQUESTED). With
  ; nothing to put back and no switch still waiting on Windows, it returns
  ; at once.
  !insertmacro KALEO_END_OURS "kaleo-dock.exe"
  StrCpy $KaleoDockLeft $0
  DetailPrint "$(kaleoPuttingBack)"
  ; It fails if the taskbar was not seen on screen within a minute or so
  ; (kaleo-watchdog's ShowRetry): then once more, and if that fails too
  ; the safety net and its program stay (KaleoTaskbarNotSeen). Its answer
  ; is compared as text: nsExec gives "error" when the program can't be
  ; started, and "error" read as a number is 0. Only "0" counts as seen.
  ; A copy installed without its watchdog can't be checked: not seen.
  ${If} ${FileExists} "$INSTDIR\kaleo-watchdog.exe"
    nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --restore'
    Pop $0
    ${If} $0 != "0"
      nsExec::Exec '"$INSTDIR\kaleo-watchdog.exe" --restore'
      Pop $0
    ${EndIf}
    ${If} $0 != "0"
      StrCpy $KaleoTaskbarNotSeen 1
      DetailPrint "$(kaleoTaskbarNotSeen)"
    ${EndIf}
  ${ElseIf} ${FileExists} "$INSTDIR\kaleo-dock.exe"
    StrCpy $KaleoTaskbarNotSeen 1
    DetailPrint "$(kaleoTaskbarNotSeen)"
  ${EndIf}
  ; Never before the taskbar was seen back, nor while a dock may still run:
  ; a watchdog left alone goes on trying, and ends by itself.
  ${If} $KaleoTaskbarNotSeen <> 1
  ${AndIf} $KaleoDockLeft = 0
    !insertmacro KALEO_END_OURS "kaleo-watchdog.exe"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro KALEO_STOP_AND_RESTORE_TASKBAR
  ; A watchdog that was left running keeps its file. Windows lets a running
  ; program be renamed, so it steps aside with the others (replace.nsh). This
  ; is what builds before that one left.
  Delete "$INSTDIR\kaleo-watchdog.old"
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

; Runs the warm-up as the user, for an installer that runs elevated: as the
; last page starts the dock (nsis_tauri_utils::RunAsUser), so with no more
; rights than Explorer has. It is not our child, so its hidden window is
; what is waited for (`warm_up` in src-tauri/src/app.rs names it).
; $0 is 1 once it has run, 0 if it wasn't seen within 5 s (the user can't
; open this folder, or Explorer isn't there). The warm-up gives itself up
; after 30 s; this wait ends after 35 s. $1 and $2 are kept as they were.
!macro KALEO_WARM_UP_AS_USER
  Push $1
  Push $2
  ; An answer the call may leave on the stack is taken off, down to this.
  Push "kaleo-mark"
  nsis_tauri_utils::RunAsUser "$INSTDIR\kaleo-dock.exe" "--warm-up"
  Pop $0
  ${If} $0 != "kaleo-mark"
    Pop $0
  ${EndIf}
  StrCpy $1 0 ; 1 once it was seen
  StrCpy $2 0 ; twentieths of a second waited
  ${Do}
    FindWindow $0 "" "Kaleo Dock warm-up"
    ${If} $0 <> 0
      StrCpy $1 1
    ${ElseIf} $1 = 1
    ${OrIf} $2 >= 100
      ${ExitDo}
    ${EndIf}
    Sleep 50
    IntOp $2 $2 + 1
  ${LoopUntil} $2 >= 700
  StrCpy $0 $1
  Pop $2
  Pop $1
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Create the WebView2 profile now, in a hidden window that touches nothing
  ; else, so the first start is as quick as every later one: WebView2's very
  ; first start takes 6 to 11 s on a fresh machine, with nothing on screen.
  ; It gives up by itself after 30 s. The status line says what is
  ; happening, so the page never looks stuck.
  ;
  ; An installer that was run as administrator has it done as the user:
  ; nothing of Kaleo's runs elevated, and the profile is never made by a
  ; program with more rights than the dock will have. If that can't be, the
  ; first start warms up instead (a slower first start, once) and one line
  ; in install.log, beside the program, says so.
  Delete "$INSTDIR\install.log"
  DetailPrint "$(kaleoGettingReady)"
  !insertmacro KALEO_IS_ELEVATED
  ${If} $0 = 1
    !insertmacro KALEO_WARM_UP_AS_USER
    ${If} $0 = 0
      DetailPrint "$(kaleoWarmUpSkipped)"
      FileOpen $0 "$INSTDIR\install.log" w
      FileWrite $0 "warm-up skipped: the installer is elevated and it could not be started as the user; the first start warms up instead$\r$\n"
      FileClose $0
    ${EndIf}
  ${Else}
    nsExec::Exec '"$INSTDIR\kaleo-dock.exe" --warm-up'
    Pop $0
  ${EndIf}
!macroend

; Empties a folder but for one entry in it: push the folder, then the
; entry's name. Nothing is moved, so an uninstall that is cut off can't lose
; the entry. $R0 to $R3 are used.
Function un.KaleoKeepOnly
  Pop $R1
  Pop $R0
  FindFirst $R2 $R3 "$R0\*.*"
  ${DoWhile} $R3 != ""
    ${If} $R3 != "."
    ${AndIf} $R3 != ".."
    ${AndIf} $R3 != $R1
      ${If} ${FileExists} "$R0\$R3\*.*"
        RMDir /r "$R0\$R3"
      ${Else}
        Delete "$R0\$R3"
      ${EndIf}
    ${EndIf}
    FindNext $R2 $R3
  ${Loop}
  FindClose $R2
FunctionEnd

; What the user put into widgets (notes, places, times, commands) is in the
; web storage of the WebView2 profile, a few KB. It stays with the settings;
; the rest of the profile, tens of MB that the next start makes again, goes.
; A folder with nothing kept in it goes too: RMDir takes only an empty one.
!macro KALEO_KEEP_WIDGET_CONTENTS
  Push "$LOCALAPPDATA\KaleoDock\WebView2"
  Push "EBWebView"
  Call un.KaleoKeepOnly
  Push "$LOCALAPPDATA\KaleoDock\WebView2\EBWebView"
  Push "Default"
  Call un.KaleoKeepOnly
  Push "$LOCALAPPDATA\KaleoDock\WebView2\EBWebView\Default"
  Push "Local Storage"
  Call un.KaleoKeepOnly
  RMDir "$LOCALAPPDATA\KaleoDock\WebView2\EBWebView\Default\Local Storage"
  RMDir "$LOCALAPPDATA\KaleoDock\WebView2\EBWebView\Default"
  RMDir "$LOCALAPPDATA\KaleoDock\WebView2\EBWebView"
  RMDir "$LOCALAPPDATA\KaleoDock\WebView2"
!macroend

; The calendar's secret link goes with the connected accounts (KD-296), with
; the copy a save can leave on its way. As the app does it
; (crates/core/src/online/kept_link.rs): a file another program holds is
; tried for a moment and then emptied, and if that fails too, the mark
; "calendar.removed" beside it keeps a reinstall from using it.
!macro KALEO_FORGET_CALENDAR_FILE NAME
  StrCpy $R0 0
  ${DoWhile} $R0 < 10
    Delete "$LOCALAPPDATA\KaleoDock\${NAME}"
    ${IfNot} ${FileExists} "$LOCALAPPDATA\KaleoDock\${NAME}"
      ${ExitDo}
    ${EndIf}
    Sleep 200
    IntOp $R0 $R0 + 1
  ${Loop}
  ${If} ${FileExists} "$LOCALAPPDATA\KaleoDock\${NAME}"
    ClearErrors
    FileOpen $R1 "$LOCALAPPDATA\KaleoDock\${NAME}" w
    ${If} ${Errors}
      StrCpy $R2 1
    ${Else}
      FileClose $R1
    ${EndIf}
  ${EndIf}
!macroend
!macro KALEO_FORGET_CALENDAR
  StrCpy $R2 0
  !insertmacro KALEO_FORGET_CALENDAR_FILE "calendar.json"
  !insertmacro KALEO_FORGET_CALENDAR_FILE "calendar.tmp"
  ${If} $R2 = 1
    FileOpen $R1 "$LOCALAPPDATA\KaleoDock\calendar.removed" w
    FileClose $R1
  ${Else}
    Delete "$LOCALAPPDATA\KaleoDock\calendar.removed"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ; An update's guard (crates/core/src/update.rs) would put the programs
    ; back. It isn't running unless an update is.
    !insertmacro KALEO_END_OURS "kaleo-update-guard.exe"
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
  ; A real uninstall frees this PC's spot on the license, if it has a key and
  ; the PC is online. Best effort: the app gives up by itself after 4 s, and
  ; is ended after 7 s whatever it does. With no key it returns at once and
  ; nothing goes online. An update never does this. The same call notes
  ; whether "Start with Windows" was on, for a reinstall
  ; (crates/core/src/win/autostart.rs).
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\kaleo-dock.exe"
    DetailPrint "$(kaleoLicense)"
    nsExec::Exec /TIMEOUT=7000 '"$INSTDIR\kaleo-dock.exe" --release-license'
    Pop $0
  ${EndIf}
  ; The installer's one line, if it left one.
  Delete "$INSTDIR\install.log"
  ; A copy a rollback couldn't finish.
  Delete "$INSTDIR\kaleo-dock.back"
  Delete "$INSTDIR\kaleo-watchdog.back"
  ; A watchdog an install left running.
  Delete "$INSTDIR\kaleo-watchdog.old"
  !insertmacro KALEO_EACH KALEO_FORGET
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Updates keep everything. A real uninstall leaves nothing in Windows: the
  ; taskbar is already back and connected accounts are forgotten
  ; (PREUNINSTALL), and this removes
  ; - the sign-in safety net,
  ; - "Start with Windows", and Windows' own note on it if the user turned it
  ;   off in Task Manager (crates/core/src/win/autostart.rs),
  ; - the installer's note of where the app was,
  ; - what comes back by itself: the WebView2 profile but for what the user
  ;   put into widgets, the logs, a downloaded update and the downloaded
  ;   wallpapers (a picked one is downloaded again when its Scene is on), and
  ;   what was found out about this PC's blur,
  ; - the calendar's secret link, as the accounts.
  ; Settings, what is in the widgets, the app times (usage.json), the last
  ; songs (played.json) and the license key stay for a reinstall, in
  ; %LOCALAPPDATA%\KaleoDock, unless "Also remove my settings" is ticked (or
  ; /DELETEAPPDATA is passed): then the whole folder goes.
  ${If} $UpdateMode <> 1
  ${AndIf} $KaleoTaskbarNotSeen <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "KaleoDockTaskbarRestore"
  ${EndIf}
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kaleo Dock"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Kaleo Dock"
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    SetShellVarContext current
    ${If} $DeleteAppDataCheckboxState = 1
    ${AndIf} $KaleoTaskbarNotSeen <> 1
      RMDir /r "$LOCALAPPDATA\KaleoDock"
    ${Else}
      !insertmacro KALEO_KEEP_WIDGET_CONTENTS
      RMDir /r "$LOCALAPPDATA\KaleoDock\logs"
      RMDir /r "$LOCALAPPDATA\KaleoDock\update"
      ; What the dock found out about this PC's blur: it does so again.
      Delete "$LOCALAPPDATA\KaleoDock\blur.json"
      Delete "$LOCALAPPDATA\KaleoDock\blur-doubt"
      ; The ink the dock picked for the wallpaper: it picks again.
      Delete "$LOCALAPPDATA\KaleoDock\tone.json"
      ${If} $KaleoTaskbarNotSeen = 1
        ; The safety net puts the user's own wallpaper back too, by the
        ; journal in this folder: only the pictures go.
        Delete "$LOCALAPPDATA\KaleoDock\wallpapers\*.jpg"
      ${Else}
        RMDir /r "$LOCALAPPDATA\KaleoDock\wallpapers"
      ${EndIf}
    ${EndIf}
    ; Also with the whole folder gone: a file another program holds isn't.
    !insertmacro KALEO_FORGET_CALENDAR
  ${EndIf}
!macroend
