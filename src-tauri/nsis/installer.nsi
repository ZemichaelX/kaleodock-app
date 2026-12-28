; Kaleo Dock installer, forked from the NSIS template that tauri-bundler 2.11.0
; ships (the bundler inside @tauri-apps/cli 2.13.0). scripts/check-nsis-template.mjs
; fails the build when the CLI is upgraded, so this file is compared with the
; new template before it ships. Every change from upstream is marked "Kaleo Dock:":
;   1. Our colours: off-white pages and ink text, never pure white.
;   2. Welcome page with our own title and text, its button reads Install.
;   3. No reinstall page and no install location page. The app installs
;      just for this user, so the flow is Welcome, Installing, Finish. An
;      update installs over the previous copy. Downgrades stay allowed.
;   4. The Installing page moves on to Finish by itself.
;   5. Finish page: our own text, Run ticked, desktop shortcut unticked.
;   6. Side and header images at the exact pixel size of each display scale,
;      picked when the installer starts, so Windows never stretches them up.
;   7. The Installing page and the uninstaller's pages are off-white too,
;      like Welcome and Finish (Windows draws inner pages grey otherwise).
; Built and checked by CI, see .github/workflows/ci.yml.

Target {{installer_target}}
Unicode {{unicode}}
ManifestDPIAware true
; Add in `dpiAwareness` `PerMonitorV2` to manifest for Windows 10 1607+ (note this should not affect lower versions since they should be able to ignore this and pick up `dpiAware` `true` set by `ManifestDPIAware true`)
; Currently undocumented on NSIS's website but is in the Docs folder of source tree, see
; https://github.com/kichik/nsis/blob/5fc0b87b819a9eec006df4967d08e522ddd651c9/Docs/src/attributes.but#L286-L300
; https://github.com/tauri-apps/tauri/pull/10106
ManifestDPIAwareness PerMonitorV2

!if "{{compression}}" == "none"
  SetCompress off
!else
  ; Set the compression algorithm. We default to LZMA.
  SetCompressor /SOLID "{{compression}}"
!endif

; Keep above !include to stay ahead of any plugin command
; see https://github.com/tauri-apps/tauri/pull/15422#discussion_r3289239624
{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{else}}
{{#each additional_plugins_paths}}
!addplugindir "{{this}}"
{{/each}}
{{/if}}

!include MUI2.nsh
!include FileFunc.nsh
!include x64.nsh
!include WordFunc.nsh
!include "FileAssociation.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!include "Win\RestartManager.nsh"
; Kaleo Dock: StrFunc.nsh is gone with the reinstall page, its only user

; The tauri directory, i.e. the one holding `tauri.conf.json`. Defined here
; rather than with the other defines below because the installer hooks are
; included on the next line and a hook can only use what is already defined,
; and pointing at a file kept next to the config is what a hook needs it for:
;   !define MUI_UNICON "${TAURIDIR}\nsis\uninstall.ico"
{{#if tauri_dir}}
!define TAURIDIR "{{tauri_dir}}"
{{/if}}

{{#if installer_hooks}}
!include "{{installer_hooks}}"
{{/if}}

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define LICENSE "{{license}}"
!define INSTALLERICON "{{installer_icon}}"
!define SIDEBARIMAGE "{{sidebar_image}}"
!define HEADERIMAGE "{{header_image}}"
!define UNINSTALLERICON "{{uninstaller_icon}}"
!define UNINSTALLERHEADERIMAGE "{{uninstaller_header_image}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ALLOWDOWNGRADES "{{allow_downgrades}}"
!define DISPLAYLANGUAGESELECTOR "{{display_language_selector}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define WEBVIEW2BOOTSTRAPPERPATH "{{webview2_bootstrapper_path}}"
!define WEBVIEW2INSTALLERPATH "{{webview2_installer_path}}"
!define MINIMUMWEBVIEW2VERSION "{{minimum_webview2_version}}"
!define WINDOWSUNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define UNINSTKEY "${WINDOWSUNINSTKEY}\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define STARTMENUFOLDER "{{start_menu_folder}}"

# additional plugins
;
; Keep above the includes below, they use plugin commands
!addplugindir "${ADDITIONALPLUGINSPATH}"

; Command line flags, set to 1 when the flag was passed to the installer
Var PassiveMode    ; /P
Var UpdateMode     ; /UPDATE
Var NoShortcutMode ; /NS

; Start menu folder picked in the start menu page,
; also used by the uninstaller to find the shortcut to delete
Var AppStartMenuFolder

; Uninstall registry key of a previous WiX installation, read by shortcuts.nsh.
; Kaleo Dock: always empty, there never was a WiX installer.
Var WixUninstallKey

; Install directory of a previous installation, read from the registry
Var PreviousInstallDir

; Main binary name of a previous installation, read from the registry.
; We used to use the product name as main binary name,
; so this is not necessarily `${MAINBINARYNAME}.exe`
Var OldMainBinaryName

; Install directory passed with `/D=`, empty if there is none.
; Kept because `MULTIUSER_INIT` overwrites $INSTDIR when install mode is `both`
Var CmdLineInstallDir

; Macros and variables only, with no instructions and no dependency on installer
; state, so that they stay safe to include from anywhere in a template
!include "console.nsh"
!include "context.nsh"
!include "dpi.nsh"
!include "process.nsh"
!include "shell.nsh"

; Functions built on top of the macros above
!include "shortcuts.nsh"

Name "${PRODUCTNAME}"
; Kaleo Dock: no engraved line at the lower left. It read 2.3 to 1 on the
; installing page (KD-559). A single space blanks it: an empty one brings
; back the NSIS default.
BrandingText " "
OutFile "${OUTFILE}"

; Kaleo Dock: a file that can't be written stops the installer. As NSIS has it,
; a person may choose Ignore and a silent install takes that answer by itself:
; the file is left out, the rest is written, and the installer ends as if all
; were well. Now a person can try again or cancel, and a silent install or an
; update ends with an exit code that says so (the update then goes back).
AllowSkipFiles off

; What the installer puts in its folder: ACT is a macro, done for each of them.
!macro KALEO_EACH ACT
  !insertmacro ${ACT} "${MAINBINARYNAME}.exe"
  {{#each binaries}}
    !insertmacro ${ACT} "{{this}}"
  {{/each}}
  {{#each resources_dirs}}
    !insertmacro ${ACT} "{{this}}"
  {{/each}}
  !insertmacro ${ACT} "uninstall.exe"
!macroend

; We don't actually use this value as default install path,
; it's just for nsis to append the product name folder in the directory selector
; https://nsis.sourceforge.io/Reference/InstallDir
!define PLACEHOLDER_INSTALL_DIR "placeholder\${PRODUCTNAME}"
InstallDir "${PLACEHOLDER_INSTALL_DIR}"

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

; Uninstaller signing command
!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

; Handle install mode, `perUser`, `perMachine` or `both`
!if "${INSTALLMODE}" == "perMachine"
  RequestExecutionLevel admin
!endif

!if "${INSTALLMODE}" == "currentUser"
  RequestExecutionLevel user
!endif

!if "${INSTALLMODE}" == "both"
  !define MULTIUSER_MUI
  !define MULTIUSER_INSTALLMODE_INSTDIR "${PRODUCTNAME}"
  !define MULTIUSER_INSTALLMODE_COMMANDLINE
  !if "${ARCH}" == "x64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !else if "${ARCH}" == "arm64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !endif
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${UNINSTKEY}"
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "CurrentUser"
  !define MULTIUSER_INSTALLMODEPAGE_SHOWUSERNAME
  !define MULTIUSER_INSTALLMODE_FUNCTION SetMultiUserInstallLocation
  !define MULTIUSER_EXECUTIONLEVEL Highest
  !include MultiUser.nsh
!endif

; Installer icon, unless an installer hook already defined one
!if "${INSTALLERICON}" != ""
  !ifndef MUI_ICON
    !define MUI_ICON "${INSTALLERICON}"
  !endif
!endif

; Installer sidebar image
!if "${SIDEBARIMAGE}" != ""
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!endif

; Enable header images for installer and uninstaller pages when either image is configured.
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
!else if "${UNINSTALLERHEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
!endif

; Installer header image
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE_BITMAP "${HEADERIMAGE}"
!endif

; Uninstaller header image
!if "${UNINSTALLERHEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE_UNBITMAP "${UNINSTALLERHEADERIMAGE}"
!endif

; Uninstaller icon, unless an installer hook already defined one
!if "${UNINSTALLERICON}" != ""
  !ifndef MUI_UNICON
    !define MUI_UNICON "${UNINSTALLERICON}"
  !endif
!endif

; Define registry key to store installer language
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "${MANUPRODUCTKEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

; Kaleo Dock: page and header colours (MUI's default background is pure white)
!define MUI_BGCOLOR F7F5F0
!define MUI_TEXTCOLOR 16181B

; Kaleo Dock: Modern UI extracts the 100% images first and then calls these,
; which put the images for this display scale in their place.
!include "${TAURIDIR}\nsis\images\images.nsh"
!define MUI_CUSTOMFUNCTION_GUIINIT KaleoGuiInit
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.KaleoGuiInit

; The header image control (1046), measured in pixels, gets the header image
; made for that size, loaded at its own size.
!macro KALEO_HEADER_IMAGE
  GetDlgItem $0 $HWNDPARENT 1046
  System::Call "*(i 0, i 0, i 0, i 0) p .r1"
  System::Call "user32::GetClientRect(p r0, p r1)"
  System::Call "*$1(i, i, i .r2, i .r3)"
  System::Free $1
  !insertmacro KALEO_PICK_HEADER $2 $3
  SetBrandingImage /IMGID=1046 /RESIZETOFIT "$PLUGINSDIR\modern-header.bmp"
!macroend

Function KaleoGuiInit
  Push $0
  Push $1
  Push $2
  Push $3
  ; The Welcome and Finish image control is 109 x 193 dialog units.
  System::Call "*(i 0, i 0, i 109, i 193) p .r1"
  System::Call "user32::MapDialogRect(p $HWNDPARENT, p r1)"
  System::Call "*$1(i, i, i .r2, i .r3)"
  System::Free $1
  !insertmacro KALEO_PICK_SIDE $2 $3
  !insertmacro KALEO_HEADER_IMAGE
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function un.KaleoGuiInit
  Push $0
  Push $1
  Push $2
  Push $3
  !insertmacro KALEO_HEADER_IMAGE
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; Kaleo Dock: inner pages (Installing, and the uninstaller's) take the page
; colour like Welcome and Finish do. The page itself and its labels and
; checkboxes are coloured; fields, buttons and the progress bar keep their
; own look.
!macro KALEO_PAGE_COLOURS
  Push $0
  Push $1
  Push $2
  FindWindow $0 "#32770" "" $HWNDPARENT
  SetCtlColors $0 "${MUI_TEXTCOLOR}" "${MUI_BGCOLOR}"
  FindWindow $1 "" "" $0
  ${DoWhile} $1 <> 0
    System::Call "user32::GetClassNameW(p r1, w .r2, i 64)"
    ${If} $2 == "Static"
      SetCtlColors $1 "${MUI_TEXTCOLOR}" "${MUI_BGCOLOR}"
    ${ElseIf} $2 == "Button"
      ; BS_CHECKBOX, BS_AUTOCHECKBOX, BS_RADIOBUTTON, BS_GROUPBOX, BS_AUTORADIOBUTTON
      System::Call "user32::GetWindowLongW(p r1, i -16) i .r2"
      IntOp $2 $2 & 0xF
      ${If} $2 = 2
      ${OrIf} $2 = 3
      ${OrIf} $2 = 4
      ${OrIf} $2 = 7
      ${OrIf} $2 = 9
        SetCtlColors $1 "${MUI_TEXTCOLOR}" "${MUI_BGCOLOR}"
      ${EndIf}
    ${EndIf}
    FindWindow $1 "" "" $0 $1
  ${Loop}
  Pop $2
  Pop $1
  Pop $0
!macroend

;Kaleo Dock: the page fills the window between the header and the line
;above the buttons, as Welcome and Finish do, so no grey frame shows round
;it. Its controls keep their place on screen.
!macro KALEO_PAGE_FILL
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  Push $9
  Push $R0
  Push $R1
  Push $R2
  FindWindow $0 "#32770" "" $HWNDPARENT
  System::Call "*(i, i, i, i) p .r1"
  ; The page now: left $2, top $3, bottom $4 in the window's client area
  System::Call "user32::GetWindowRect(p r0, p r1)"
  System::Call "user32::MapWindowPoints(p 0, p $HWNDPARENT, p r1, i 2)"
  System::Call "*$1(i .r2, i .r3, i, i .r4)"
  ; The client area: width $5, height $6
  System::Call "user32::GetClientRect(p $HWNDPARENT, p r1)"
  System::Call "*$1(i, i, i .r5, i .r6)"
  ; Room: from the lowest edge of what is above the page ($7) to the
  ; highest edge of what is below it ($8). Shown controls are those with
  ; WS_VISIBLE: on an uninstaller's first page the window itself is not on
  ; screen yet, so IsWindowVisible would call every control hidden.
  StrCpy $7 0
  StrCpy $8 $6
  FindWindow $9 "" "" $HWNDPARENT
  ${DoWhile} $9 <> 0
    System::Call "user32::GetWindowLongW(p r9, i -16) i .R0"
    IntOp $R0 $R0 & 0x10000000
    ${If} $9 <> $0
    ${AndIf} $R0 <> 0
      System::Call "user32::GetWindowRect(p r9, p r1)"
      System::Call "user32::MapWindowPoints(p 0, p $HWNDPARENT, p r1, i 2)"
      System::Call "*$1(i, i .R1, i, i .R2)"
      ${If} $R2 <= $3
      ${AndIf} $R2 > $7
        StrCpy $7 $R2
      ${EndIf}
      ${If} $R1 >= $4
      ${AndIf} $R1 < $8
        StrCpy $8 $R1
      ${EndIf}
    ${EndIf}
    FindWindow $9 "" "" $HWNDPARENT $9
  ${Loop}
  ; SWP_NOZORDER | SWP_NOACTIVATE
  IntOp $R1 $8 - $7
  System::Call "user32::SetWindowPos(p r0, p 0, i 0, i r7, i r5, i R1, i 0x14)"
  ; The page moved left by $2 and up by $3 - $7: move its controls back
  IntOp $3 $3 - $7
  FindWindow $9 "" "" $0
  ${DoWhile} $9 <> 0
    System::Call "user32::GetWindowRect(p r9, p r1)"
    System::Call "user32::MapWindowPoints(p 0, p r0, p r1, i 1)"
    System::Call "*$1(i .R1, i .R2)"
    IntOp $R1 $R1 + $2
    IntOp $R2 $R2 + $3
    ; SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
    System::Call "user32::SetWindowPos(p r9, p 0, i R1, i R2, i 0, i 0, i 0x15)"
    FindWindow $9 "" "" $0 $9
  ${Loop}
  System::Free $1
  Pop $R2
  Pop $R1
  Pop $R0
  Pop $9
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

Function KaleoPageColours
  !insertmacro KALEO_PAGE_FILL
  !insertmacro KALEO_PAGE_COLOURS
FunctionEnd

Function un.KaleoPageColours
  !insertmacro KALEO_PAGE_FILL
  !insertmacro KALEO_PAGE_COLOURS
FunctionEnd

; Installer pages, must be ordered as they appear
; 1. Welcome Page
; Kaleo Dock: our title and text, and the button says what it does
!define MUI_WELCOMEPAGE_TITLE "$(kaleoWelcomeTitle)"
!define MUI_WELCOMEPAGE_TEXT "$(kaleoWelcomeText)"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!define MUI_PAGE_CUSTOMFUNCTION_SHOW KaleoWelcomeShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE KaleoWelcomeLeave
!insertmacro MUI_PAGE_WELCOME

; Kaleo Dock: the next page is Installing, so the button reads Install
Function KaleoWelcomeShow
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:$(^InstallBtn)"
FunctionEnd

; 2. License Page (if defined)
!if "${LICENSE}" != ""
  !define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
  !insertmacro MUI_PAGE_LICENSE "${LICENSE}"
!endif

; 3. Install mode (if it is set to `both`)
!if "${INSTALLMODE}" == "both"
  !define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
  !insertmacro MULTIUSER_PAGE_INSTALLMODE
!endif

; 4. and 5. Kaleo Dock: no reinstall page and no install location page.
;    It installs per user in %LOCALAPPDATA%\Kaleo Dock (or where /D= says)
;    and an update installs over the previous copy.

; 6. Start menu shortcut page
!if "${STARTMENUFOLDER}" != ""
  !define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
  !define MUI_STARTMENUPAGE_DEFAULTFOLDER "${STARTMENUFOLDER}"
!else
  !define MUI_PAGE_CUSTOMFUNCTION_PRE Skip
!endif
!insertmacro MUI_PAGE_STARTMENU Application $AppStartMenuFolder

; 7. Installation page
; Kaleo Dock: our page colour, and in the details list too
!define MUI_PAGE_CUSTOMFUNCTION_SHOW KaleoPageColours
!define MUI_INSTFILESPAGE_COLORS "${MUI_TEXTCOLOR} ${MUI_BGCOLOR}"
!insertmacro MUI_PAGE_INSTFILES

; 8. Finish page
;
; Kaleo Dock: move on to the finish page by itself. "Show details" is still
; there while it installs.
; Use show readme button in the finish page as a button create a desktop shortcut
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(createDesktop)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateOrUpdateDesktopShortcut
; Kaleo Dock: a desktop shortcut only when asked for
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
; Show run app after installation.
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION RunMainBinary
; Kaleo Dock: our finish text. Someone new also reads when the free days
; start, that it starts with Windows from now on (KD-584) and the Scenes'
; keys; the text's box is the large one for it, and KaleoFinishShow makes it
; taller still.
Var KaleoFinishText
!define MUI_FINISHPAGE_RUN_TEXT "$(kaleoRun)"
!define MUI_FINISHPAGE_TITLE "$(kaleoFinishTitle)"
!define MUI_FINISHPAGE_TEXT "$KaleoFinishText"
!define MUI_FINISHPAGE_TEXT_LARGE
!define MUI_PAGE_CUSTOMFUNCTION_PRE KaleoFinishPre
!define MUI_PAGE_CUSTOMFUNCTION_SHOW KaleoFinishShow
; Allow hooks to `!undef` or redefine the finish page defines above
!ifmacrodef NSIS_HOOK_PREFINISHPAGE
  !insertmacro NSIS_HOOK_PREFINISHPAGE
!endif
!insertmacro MUI_PAGE_FINISH

; Kaleo Dock: the free days started with the first start on this account,
; which leaves license.json. Over that, or with a key, they don't start
; again, so the page doesn't say it.
Function KaleoFinishPre
  StrCpy $KaleoFinishText "$(kaleoFinishTextNew)"
  ${If} ${FileExists} "$LOCALAPPDATA\KaleoDock\license.json"
  ${OrIf} ${FileExists} "$LOCALAPPDATA\KaleoDock\license.copy.json"
    StrCpy $KaleoFinishText "$(kaleoFinishText)"
  ${EndIf}
  Call SkipIfPassive
FunctionEnd

; Kaleo Dock: moves a control of the finish page down by $2 pixels.
!macro KALEO_FINISH_DOWN CONTROL
  System::Call "user32::GetWindowRect(p ${CONTROL}, p r1)"
  System::Call "user32::MapWindowPoints(p 0, p $mui.FinishPage, p r1, i 2)"
  System::Call "*$1(i .r3, i .r4)"
  IntOp $4 $4 + $2
  ; SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
  System::Call "user32::SetWindowPos(p ${CONTROL}, p 0, i r3, i r4, i 0, i 0, i 0x15)"
!macroend

; Kaleo Dock: the text for someone new has more lines than Modern UI's large
; box: it is 20 dialog units taller, and the two boxes to tick below it are as
; much further down.
Function KaleoFinishShow
  ${If} $KaleoFinishText == "$(kaleoFinishTextNew)"
    Push $1
    Push $2
    Push $3
    Push $4
    System::Call "*(i 0, i 0, i 0, i 20) p .r1"
    System::Call "user32::MapDialogRect(p $HWNDPARENT, p r1)"
    System::Call "*$1(i, i, i, i .r2)"
    System::Call "user32::GetClientRect(p $mui.FinishPage.Text, p r1)"
    System::Call "*$1(i, i, i .r3, i .r4)"
    IntOp $4 $4 + $2
    ; SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    System::Call "user32::SetWindowPos(p $mui.FinishPage.Text, p 0, i 0, i 0, i r3, i r4, i 0x16)"
    !insertmacro KALEO_FINISH_DOWN $mui.FinishPage.Run
    !insertmacro KALEO_FINISH_DOWN $mui.FinishPage.ShowReadme
    System::Free $1
    Pop $4
    Pop $3
    Pop $2
    Pop $1
  ${EndIf}
FunctionEnd

Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
FunctionEnd

; Uninstaller Pages
; 1. Confirm uninstall page
!include "pages\uninstall-confirm.nsh"
; Kaleo Dock: what stays and what goes, before the click that does it
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(kaleoUninstallText)"
; Kaleo Dock: our page colour once the page has added its checkbox
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.KaleoConfirmShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.ConfirmLeave
!define MUI_PAGE_CUSTOMFUNCTION_PRE un.SkipIfPassive
!insertmacro MUI_UNPAGE_CONFIRM

Function un.KaleoConfirmShow
  Call un.ConfirmShow
  Call un.KaleoPageColours
FunctionEnd

; 2. Uninstalling Page
; Kaleo Dock: our page colour (the details list colours are set above)
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.KaleoPageColours
!insertmacro MUI_UNPAGE_INSTFILES

;Languages
; Kaleo Dock: no reinstall page, so no `choowHowToInstall` fallback for it
{{#each languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
{{/each}}
!insertmacro MUI_RESERVEFILE_LANGDLL
{{#each language_files}}
  !include "{{this}}"
{{/each}}

!include "${TAURIDIR}\nsis\replace.nsh"

; Kaleo Dock: copies the files, in a second run of this installer that nobody
; sees (`/S /COPY`). NSIS answers a write that fails with a box of its own and
; stops where it is: here that ends the second run with an exit code, and the
; first one puts the old files back.
Function KaleoCopy
  SetOutPath $INSTDIR

  ; Copy main executable
  File "${MAINBINARYSRCPATH}"

  ; Copy resources
  {{#each resources_dirs}}
    CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
    File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}

  ; Copy external binaries
  {{#each binaries}}
    File /a "/oname={{this}}" "{{no-escape @key}}"
  {{/each}}
FunctionEnd

Function .onInit
  ${GetOptions} $CMDLINE "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $CMDLINE "/NS" $NoShortcutMode
  ${IfNot} ${Errors}
    StrCpy $NoShortcutMode 1
  ${EndIf}

  ${GetOptions} $CMDLINE "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  !if "${DISPLAYLANGUAGESELECTOR}" == "true"
    !insertmacro MUI_LANGDLL_DISPLAY
  !endif

  !insertmacro SetContext

  ; Kaleo Dock: there is no WiX installation to migrate from
  StrCpy $WixUninstallKey ""

  ${If} $INSTDIR != "${PLACEHOLDER_INSTALL_DIR}"
    ; Remember the install dir passed with `/D=`,
    ; `MULTIUSER_INIT` overwrites $INSTDIR when install mode is `both`
    StrCpy $CmdLineInstallDir $INSTDIR
  ${Else}
    ; Set default install location
    !if "${INSTALLMODE}" == "perMachine"
      ${If} ${RunningX64}
        !if "${ARCH}" == "x64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else if "${ARCH}" == "arm64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else
          StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
        !endif
      ${Else}
        StrCpy $INSTDIR "$PROGRAMFILES\${PRODUCTNAME}"
      ${EndIf}
    !else if "${INSTALLMODE}" == "currentUser"
      StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"
    !endif

    Call RestorePreviousInstallLocation
  ${EndIf}


  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_INIT
  !endif

  ; Kaleo Dock: the downgrade check went with the reinstall page
  !if "${ALLOWDOWNGRADES}" == "false"
    !error "allowDowngrades false needs the reinstall page this template removed"
  !endif

  ; Kaleo Dock: the two runs nobody sees. They end here.
  ${If} ${Silent}
    ${GetOptions} $CMDLINE "/COPY" $KaleoPart
    ${IfNot} ${Errors}
      ; Any other end than Quit is a failure too.
      SetErrorLevel 2
      Call KaleoCopy
      SetErrorLevel 0
      Quit
    ${EndIf}
    ; An update asks before the dock closes whether it can be installed:
    ; crates/core/src/update.rs has what the exit codes say.
    ${GetOptions} $CMDLINE "/CHECK" $KaleoPart
    ${IfNot} ${Errors}
      Call KaleoCheck
      ${If} $KaleoMissing > 0
        IntOp $KaleoMissing $KaleoMissing + ${KALEO_EXIT_ROOM}
        SetErrorLevel $KaleoMissing
      ${ElseIf} $KaleoHeld != ""
        SetErrorLevel 2
      ${Else}
        SetErrorLevel 0
      ${EndIf}
      Quit
    ${EndIf}
  ${EndIf}
FunctionEnd

; Kaleo Dock: ours, in place of the bundler's webview2.nsh. That one downloads
; Microsoft's small installer with NSISdl, which leaves out the "https" of an
; address: it came unprotected and unchecked, and then ran. When it failed the
; page said "connecting to host" and closed the door. Here the small installer
; is inside ours (embedBootstrapper) and fetches WebView2 itself, checked. The
; person reads what is being fetched and for how long, what is missing if it
; can't be, and what to do.
;
; Sections run in the order they are declared, so this has to stay above
; `Section Install`: until WebView2 is there nothing of Kaleo's is touched, and
; the Windows taskbar, or a dock that runs, stays as it is.
!define WEBVIEW2APPGUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!if "${WEBVIEW2BOOTSTRAPPERPATH}" == ""
  !error "tauri.conf.json: webviewInstallMode has to be embedBootstrapper"
!endif
; How often to ask whether to go on, in seconds: a slow line is no error.
!define /ifndef KALEO_WEBVIEW2_ASK 900

; The version on this PC, or empty.
Var KaleoWebView2
; What Microsoft's installer ended with.
Var KaleoWebView2Code
; Seconds it has run, and whole minutes of them for the status line.
Var KaleoWebView2Seconds
Var KaleoWebView2Minutes

!macro KALEO_FIND_WEBVIEW2
  ReadRegStr $KaleoWebView2 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${If} $KaleoWebView2 == ""
  ${OrIf} $KaleoWebView2 == "0.0.0.0"
    ReadRegStr $KaleoWebView2 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}
  ; What Microsoft's uninstaller can leave behind.
  ${If} $KaleoWebView2 == "0.0.0.0"
    StrCpy $KaleoWebView2 ""
  ${EndIf}
!macroend

; Runs Microsoft's installer and waits for it, with the minutes in the status
; line. $KaleoWebView2Code is its exit code, "stopped" if the person didn't
; want to wait any longer, or "error" if it couldn't be started.
!macro KALEO_GET_WEBVIEW2
  Push $1
  Push $2
  Push $3
  Push $4
  StrCpy $KaleoWebView2Code "error"
  StrCpy $KaleoWebView2Seconds 0
  System::Alloc 104 ; STARTUPINFOW
  Pop $1
  System::Alloc 24 ; PROCESS_INFORMATION
  Pop $2
  System::Call 'ntdll::memset(p r1, i 0, p 104)'
  System::Call '*$1(i 104)'
  StrCpy $4 '"$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" ${WEBVIEW2INSTALLERARGS} /install'
  System::Call 'kernel32::CreateProcessW(p 0, w r4, p 0, p 0, i 0, i 0, p 0, p 0, p r1, p r2) i .r3'
  ${If} $3 <> 0
    System::Call '*$2(p .r3, p .r4)'
    System::Call 'kernel32::CloseHandle(p r4)'
    ${Do}
      System::Call 'kernel32::WaitForSingleObject(p r3, i 1000) i .r4'
      ${If} $4 = 0
        System::Call 'kernel32::GetExitCodeProcess(p r3, *i .r4)'
        StrCpy $KaleoWebView2Code $4
        ${ExitDo}
      ${EndIf}
      IntOp $KaleoWebView2Seconds $KaleoWebView2Seconds + 1
      IntOp $4 $KaleoWebView2Seconds % 60
      ${If} $4 = 0
        IntOp $KaleoWebView2Minutes $KaleoWebView2Seconds / 60
        SetDetailsPrint textonly
        DetailPrint "$(kaleoWebView2Still)"
        SetDetailsPrint both
      ${EndIf}
      IntOp $4 $KaleoWebView2Seconds % ${KALEO_WEBVIEW2_ASK}
      ${If} $4 = 0
      ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION "$(kaleoWebView2Slow)" /SD IDNO IDNO`
        System::Call 'kernel32::TerminateProcess(p r3, i 1)'
        StrCpy $KaleoWebView2Code "stopped"
      ${EndIf}
    ${LoopUntil} $KaleoWebView2Code == "stopped"
    System::Call 'kernel32::CloseHandle(p r3)'
  ${EndIf}
  System::Free $1
  System::Free $2
  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

Section WebView2
  !insertmacro KALEO_FIND_WEBVIEW2
  ; An update never stops for it: the version before ran with it.
  ${If} $KaleoWebView2 == ""
  ${AndIf} $UpdateMode <> 1
    InitPluginsDir
    File "/oname=$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" "${WEBVIEW2BOOTSTRAPPERPATH}"
    ${Do}
      DetailPrint "$(kaleoWebView2Getting)"
      !insertmacro KALEO_GET_WEBVIEW2
      !insertmacro KALEO_FIND_WEBVIEW2
      ${If} $KaleoWebView2 != ""
        ${ExitDo}
      ${EndIf}
      ${If} $KaleoWebView2Code == "stopped"
        Abort "$(kaleoWebView2Missing)"
      ${EndIf}
      ${If} $KaleoWebView2Code != "error"
        IntFmt $KaleoWebView2Code "0x%08X" $KaleoWebView2Code
      ${EndIf}
      DetailPrint "$(kaleoWebView2Failed)"
      ${If} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(kaleoWebView2Retry)" /SD IDCANCEL IDCANCEL`
        Abort "$(kaleoWebView2Missing)"
      ${EndIf}
    ${Loop}
  ${EndIf}
SectionEnd

; Size of the installation in KB and the amount of files and directories
; it contains, only the size is used but `${GetSize}` needs all three
Var InstalledSize
Var InstalledFileCount
Var InstalledDirCount

Section Install
  SetOutPath $INSTDIR

  ; Kaleo Dock: first whether it can be done, while a dock that runs still
  ; runs. By hand the Welcome page has asked already.
  Call KaleoCheck
  ${If} $KaleoMissing > 0
  ${OrIf} $KaleoHeld != ""
    Call KaleoGiveUp
  ${EndIf}
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $KaleoRan

  !ifmacrodef NSIS_HOOK_PREINSTALL
    !insertmacro NSIS_HOOK_PREINSTALL
  !endif

  ; Kaleo Dock: with nobody there to answer, a dock that can't be closed is an
  ; end with an exit code. The macro below would leave the window standing.
  ${If} $KaleoDockLeft <> 0
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      Call KaleoGiveUp
    ${EndIf}
  ${EndIf}
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Kaleo Dock: the old files step aside, the new ones come, and if one can't,
  ; the old ones step back.
  Call KaleoReplace

  ; Create file associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
       !insertmacro APP_ASSOCIATE "{{ext}}" "{{or association.name ext}}" "{{association-description association.description ext}}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0" "Open with ${PRODUCTNAME}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
    {{/each}}
  {{/each}}

  ; Register deep links
  {{#each deep_link_protocols as |protocol| ~}}
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "URL Protocol" ""
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "" "URL:${BUNDLEID} protocol"
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  {{/each}}

  ; Create uninstaller
  ClearErrors
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ${If} ${Errors}
    Call KaleoGiveUp
  ${EndIf}
  ; Kaleo Dock: the new version is whole, the old one can go
  !insertmacro KALEO_EACH KALEO_FORGET

  ; Save $INSTDIR in registry for future installations
  WriteRegStr SHCTX "${MANUPRODUCTKEY}" "" $INSTDIR

  !if "${INSTALLMODE}" == "both"
    ; Save install mode to be selected by default for the next installation such as updating
    ; or when uninstalling
    WriteRegStr SHCTX "${UNINSTKEY}" $MultiUser.InstallMode 1
  !endif

  ; Remove old main binary if it doesn't match new main binary name
  ReadRegStr $OldMainBinaryName SHCTX "${UNINSTKEY}" "MainBinaryName"
  ${If} $OldMainBinaryName != ""
  ${AndIf} $OldMainBinaryName != "${MAINBINARYNAME}.exe"
    Delete "$INSTDIR\$OldMainBinaryName"
  ${EndIf}

  ; Save current MAINBINARYNAME for future updates
  WriteRegStr SHCTX "${UNINSTKEY}" "MainBinaryName" "${MAINBINARYNAME}.exe"

  ; Registry information for add/remove programs
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr SHCTX "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" "1"
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoRepair" "1"

  ${GetSize} "$INSTDIR" "/M=uninstall.exe /S=0K /G=0" $InstalledSize $InstalledFileCount $InstalledDirCount
  IntOp $InstalledSize $InstalledSize + ${ESTIMATEDSIZE}
  IntFmt $InstalledSize "0x%08X" $InstalledSize
  WriteRegDWORD SHCTX "${UNINSTKEY}" "EstimatedSize" "$InstalledSize"

  !if "${HOMEPAGE}" != ""
    WriteRegStr SHCTX "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
    WriteRegStr SHCTX "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}"
    WriteRegStr SHCTX "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}"
  !endif

  ; Create start menu shortcut
  !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
    Call CreateOrUpdateStartMenuShortcut
  !insertmacro MUI_STARTMENU_WRITE_END

  ; Create desktop shortcut for silent and passive installers
  ; because finish page will be skipped
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}

  !ifmacrodef NSIS_HOOK_POSTINSTALL
    !insertmacro NSIS_HOOK_POSTINSTALL
  !endif

  ; Auto close this page for passive mode
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

; Arguments passed with the `/ARGS` flag,
; forwarded to the app when it is started by the installer
Var LaunchArgs

Function .onInstSuccess
  ; Check for `/R` flag only in silent and passive installers because
  ; GUI installer has a toggle for the user to (re)start the app
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetOptions} $CMDLINE "/R" $LaunchArgs
    ${IfNot} ${Errors}
      ${GetOptions} $CMDLINE "/ARGS" $LaunchArgs
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" "$LaunchArgs"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  !insertmacro SetContext

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_UNINIT
  !endif

  !insertmacro MUI_UNGETLANGUAGE

  ${GetOptions} $CMDLINE "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $CMDLINE "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  ; Delete app data without user interaction (e.g. in silent or passive mode),
  ; also pre-checks the `Delete app data` check box in interactive mode
  ${GetOptions} $CMDLINE "/DELETEAPPDATA" $DeleteAppDataCheckboxState
  ${IfNot} ${Errors}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
FunctionEnd

{{#if deep_link_protocols}}
; Command a deep link protocol is registered to open,
; used to check whether the protocol belongs to this app
Var DeepLinkCommand
{{/if}}

Section Uninstall

  !ifmacrodef NSIS_HOOK_PREUNINSTALL
    !insertmacro NSIS_HOOK_PREUNINSTALL
  !endif

  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Delete the app directory and its content from disk
  ; Copy main executable
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"

  ; Delete resources
  {{#each resources}}
    Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}

  ; Delete external binaries. Kaleo: not the watchdog while the taskbar
  ; has not been seen on screen, since the sign-in safety net runs it
  ; (hooks.nsh, KaleoTaskbarNotSeen).
  {{#each binaries}}
    ${If} $KaleoTaskbarNotSeen = 1
    ${AndIf} "{{this}}" == "kaleo-watchdog.exe"
      DetailPrint "$(kaleoTaskbarNotSeen)"
    ${Else}
      Delete "$INSTDIR\\{{this}}"
    ${EndIf}
  {{/each}}

  ; Delete app associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      !insertmacro APP_UNASSOCIATE "{{ext}}" "{{or association.name ext}}"
    {{/each}}
  {{/each}}

  ; Delete deep links
  {{#each deep_link_protocols as |protocol| ~}}
    ReadRegStr $DeepLinkCommand SHCTX "Software\Classes\\{{protocol}}\shell\open\command" ""
    ${If} $DeepLinkCommand == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
      DeleteRegKey SHCTX "Software\Classes\\{{protocol}}"
    ${EndIf}
  {{/each}}


  ; Delete uninstaller
  Delete "$INSTDIR\uninstall.exe"

  {{#each resources_ancestors}}
  RMDir /REBOOTOK "$INSTDIR\\{{this}}"
  {{/each}}
  RMDir "$INSTDIR"

  ; Remove shortcuts if not updating
  ${If} $UpdateMode <> 1
    !insertmacro DeleteAppUserModelId

    ; Remove start menu shortcut
    !insertmacro MUI_STARTMENU_GETFOLDER Application $AppStartMenuFolder
    !insertmacro IsShortcutTarget "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
      RMDir "$SMPROGRAMS\$AppStartMenuFolder"
    ${EndIf}
    !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    ${EndIf}

    ; Remove desktop shortcuts
    !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      !insertmacro UnpinShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
      Delete "$DESKTOP\${PRODUCTNAME}.lnk"
    ${EndIf}
  ${EndIf}

  ; Remove registry information for add/remove programs
  !if "${INSTALLMODE}" == "both"
    DeleteRegKey SHCTX "${UNINSTKEY}"
  !else if "${INSTALLMODE}" == "perMachine"
    DeleteRegKey HKLM "${UNINSTKEY}"
  !else
    DeleteRegKey HKCU "${UNINSTKEY}"
  !endif

  ; Removes the Autostart entry for ${PRODUCTNAME} from the HKCU Run key if it exists.
  ; This ensures the program does not launch automatically after uninstallation if it exists.
  ; If it doesn't exist, it does nothing.
  ; We do this when not updating (to preserve the registry value on updates)
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  ${EndIf}

  ; Delete app data if the checkbox is selected
  ; and if not updating
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; Clear the install location $INSTDIR from registry
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"

    ; Clear the install language from registry
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"
    DeleteRegKey /ifempty HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"

    SetShellVarContext current
    RmDir /r "$APPDATA\${BUNDLEID}"
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
  ${EndIf}

  !ifmacrodef NSIS_HOOK_POSTUNINSTALL
    !insertmacro NSIS_HOOK_POSTUNINSTALL
  !endif

  ; Auto close if passive mode or updating
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

!if "${INSTALLMODE}" == "both"
Function SetMultiUserInstallLocation
  ; MultiUser defaults to the installer's Program Files folder. Use the app's
  ; architecture when a native x64 installer contains a 32-bit application.
  !if "${ARCH}" == "x86"
    ${If} $MultiUser.InstallMode == "AllUsers"
      StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
    ${EndIf}
  !endif

  Call RestorePreviousInstallLocation
FunctionEnd
!endif

Function RestorePreviousInstallLocation
  ; Install dir passed with `/D=` takes precedence
  ${If} $CmdLineInstallDir != ""
    StrCpy $INSTDIR $CmdLineInstallDir
    Return
  ${EndIf}

  ReadRegStr $PreviousInstallDir SHCTX "${MANUPRODUCTKEY}" ""
  StrCmp $PreviousInstallDir "" +2 0
    StrCpy $INSTDIR $PreviousInstallDir
FunctionEnd

Function Skip
  Abort
FunctionEnd

Function SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd
Function un.SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd
