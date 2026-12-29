; Kaleo Dock: putting a version in the place of the one before, or leaving that
; one as it was (KD-283, KD-284). In order:
;   1. KaleoCheck, before the dock closes: is there room on the disk, and can
;      every file be replaced. By hand it is asked as Install is pressed, so
;      nothing has changed yet; an update asks before it quits (/CHECK).
;   2. The old files step aside: "name.old" beside them.
;   3. The new ones are copied by a second, silent run of this installer
;      (/COPY). Whatever goes wrong in it, NSIS shows no box of its own.
;   4. If that fails, the old files step back and the dock starts again.
; An update never shows a box: it ends with exit code 2.

; What Kaleo needs beside its files: the first start makes a WebView2 profile.
!define KALEO_SPARE_MB 50
; /CHECK ends with this and the missing MB when there isn't enough room.
!define KALEO_EXIT_ROOM 1000000

; MB that are missing on the disk, or 0.
Var KaleoMissing
; What can't be replaced or written, or "".
Var KaleoHeld
; "0" if a dock ran for this account as it was asked to close.
Var KaleoRan
; 1 from when the old files step aside, and from when new ones may be there.
Var KaleoAside
Var KaleoCopying
; 1 if there was a version before.
Var KaleoHadOne
; Why it didn't work, for the person.
Var KaleoWhy
; Only to read a switch of the command line.
Var KaleoPart

; $KaleoHeld is NAME if another program keeps it from being replaced. Asked
; for with the right to rename it, which a program that runs allows, and the
; dock itself still does.
!macro KALEO_LOOK NAME
  ${If} $KaleoHeld == ""
  ${AndIf} ${FileExists} "$INSTDIR\${NAME}"
    ; DELETE, shared with everyone; the flag lets a folder be opened too.
    System::Call 'kernel32::CreateFileW(w "$INSTDIR\${NAME}", i 0x10000, i 7, p 0, i 3, i 0x02000000, p 0) p .r1'
    ${If} $1 P= -1
      StrCpy $KaleoHeld "${NAME}"
    ${Else}
      System::Call 'kernel32::CloseHandle(p r1)'
    ${EndIf}
  ${EndIf}
!macroend

; Sets $KaleoMissing and $KaleoHeld. Changes nothing.
Function KaleoCheck
  Push $0
  Push $1
  Push $2
  StrCpy $KaleoMissing 0
  ; The nearest folder that is there already, or the drive itself: an empty
  ; one doesn't count as a folder that is there.
  StrCpy $0 $INSTDIR
  ${DoUntil} ${FileExists} "$0\*.*"
    ${GetParent} $0 $1
    ${If} $1 == ""
      ${ExitDo}
    ${EndIf}
    StrCpy $0 $1
  ${Loop}
  StrCpy $2 0
  System::Call 'kernel32::GetDiskFreeSpaceExW(w "$0\", *l .r1, p 0, p 0) i .r2'
  ${If} $2 <> 0
    System::Int64Op $1 / 1048576
    Pop $1
    ; The old files stay until the new ones are whole, so all of it is needed.
    IntOp $2 ${ESTIMATEDSIZE} / 1024
    IntOp $2 $2 + ${KALEO_SPARE_MB}
    ${If} $1 < $2
      IntOp $KaleoMissing $2 - $1
    ${EndIf}
  ${EndIf}
  ; A virus scanner lets go after a moment.
  StrCpy $2 0
  ${Do}
    StrCpy $KaleoHeld ""
    !insertmacro KALEO_EACH KALEO_LOOK
    IntOp $2 $2 + 1
    ${If} $KaleoHeld == ""
    ${OrIf} $2 >= 10
      ${ExitDo}
    ${EndIf}
    Sleep 500
  ${Loop}
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; $KaleoWhy, from what KaleoCheck found.
!macro KALEO_WHY
  ${If} $KaleoMissing > 0
    StrCpy $KaleoWhy "$(kaleoNoRoom)"
  ${ElseIf} $KaleoHeld != ""
    StrCpy $KaleoWhy "$(kaleoIsHeld)"
  ${EndIf}
!macroend

; "Install" was pressed. What is in the way is said here, and the page stays,
; so the person can put it right and press again.
Function KaleoWelcomeLeave
  Call KaleoCheck
  ${If} $KaleoMissing > 0
  ${OrIf} $KaleoHeld != ""
    !insertmacro KALEO_WHY
    MessageBox MB_OK|MB_ICONEXCLAMATION "$KaleoWhy"
    Abort
  ${EndIf}
FunctionEnd

; Takes away what an install before this one left aside. A watchdog that was
; left running keeps its file, but lets it be renamed.
!macro KALEO_FORGET NAME
  Delete "$INSTDIR\${NAME}.gone"
  ${If} ${FileExists} "$INSTDIR\${NAME}.old"
    ${If} ${FileExists} "$INSTDIR\${NAME}.old\*.*"
      RMDir /r "$INSTDIR\${NAME}.old"
    ${Else}
      Delete "$INSTDIR\${NAME}.old"
      ${If} ${FileExists} "$INSTDIR\${NAME}.old"
        Rename "$INSTDIR\${NAME}.old" "$INSTDIR\${NAME}.gone"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; An install that the power went out on has left the old one aside.
!macro KALEO_FIND_AGAIN NAME
  ${IfNot} ${FileExists} "$INSTDIR\${NAME}"
  ${AndIf} ${FileExists} "$INSTDIR\${NAME}.old"
    Rename "$INSTDIR\${NAME}.old" "$INSTDIR\${NAME}"
  ${EndIf}
!macroend

!macro KALEO_ASIDE NAME
  ${If} $KaleoHeld == ""
  ${AndIf} ${FileExists} "$INSTDIR\${NAME}"
    StrCpy $KaleoHadOne 1
    StrCpy $1 0
    ${Do}
      ClearErrors
      Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.old"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      IntOp $1 $1 + 1
      ${If} $1 >= 20
        StrCpy $KaleoHeld "${NAME}"
        ${ExitDo}
      ${EndIf}
      Sleep 500
    ${Loop}
  ${EndIf}
!macroend

; The old one in its place again. A new one only just copied may be held for a
; moment by what looks at it.
!macro KALEO_BACK NAME
  StrCpy $1 0
  ${Do}
    ${If} $KaleoCopying = 1
      RMDir /r "$INSTDIR\${NAME}"
      Delete "$INSTDIR\${NAME}"
    ${EndIf}
    ${IfNot} ${FileExists} "$INSTDIR\${NAME}.old"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    Rename "$INSTDIR\${NAME}.old" "$INSTDIR\${NAME}"
    ${IfNot} ${Errors}
      ${ExitDo}
    ${EndIf}
    IntOp $1 $1 + 1
    Sleep 500
  ${LoopUntil} $1 >= 20
!macroend

Function KaleoReplace
  Push $0
  Push $1
  StrCpy $KaleoHeld ""
  !insertmacro KALEO_EACH KALEO_FIND_AGAIN
  !insertmacro KALEO_EACH KALEO_FORGET
  StrCpy $KaleoAside 1
  !insertmacro KALEO_EACH KALEO_ASIDE
  ${If} $KaleoHeld != ""
    Call KaleoGiveUp
  ${EndIf}
  StrCpy $KaleoCopying 1
  DetailPrint "$(kaleoCopying)"
  SetDetailsPrint none
  ClearErrors
  StrCpy $0 "error"
  ExecWait '"$EXEPATH" /S /COPY /D=$INSTDIR' $0
  SetDetailsPrint both
  ; Compared as text: "error" read as a number is 0.
  ${If} $0 != "0"
    Call KaleoGiveUp
  ${EndIf}
  ; Said to be installed only with its programs there. A virus scanner can
  ; take one away the moment it is written.
  ${IfNot} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
  ${OrIfNot} ${FileExists} "$INSTDIR\kaleo-watchdog.exe"
    StrCpy $KaleoWhy "$(kaleoProgramGone)"
    Call KaleoGiveUp
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd

; It can't be installed: everything as it was, and the installer ends with exit
; code 2. Only a person who installs by hand reads why.
Function KaleoGiveUp
  SetDetailsPrint none
  ${If} $KaleoAside = 1
    !insertmacro KALEO_EACH KALEO_BACK
  ${EndIf}
  ${If} $KaleoWhy == ""
    ; Measured again, with the old files back and the new ones gone.
    ${If} $KaleoHeld == ""
      Call KaleoCheck
    ${EndIf}
    !insertmacro KALEO_WHY
  ${EndIf}
  ${If} $KaleoWhy == ""
    StrCpy $KaleoWhy "$(kaleoNotCopied)"
  ${EndIf}
  ${If} $KaleoRan == "0"
  ${AndIf} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ; An update's guard starts the old version itself.
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
    Pop $0
  ${EndIf}
  ${If} $PassiveMode <> 1
  ${AndIfNot} ${Silent}
    ${If} $KaleoHadOne = 1
      StrCpy $KaleoWhy "$KaleoWhy$\n$\n$(kaleoIsBack)"
    ${EndIf}
    MessageBox MB_OK|MB_ICONEXCLAMATION "$KaleoWhy"
  ${EndIf}
  ; Nothing is left of a first install that didn't work.
  SetOutPath $TEMP
  RMDir "$INSTDIR"
  SetErrorLevel 2
  Quit
FunctionEnd
