; English text for the installer and uninstaller. Replaces Tauri's default
; file so the wording follows our copy rules (short, no exclamation marks)
; and the uninstaller's checkbox says what it does. Holds every string our
; template (installer.nsi) and the files it includes use, and only those.
LangString kaleoWelcomeTitle ${LANG_ENGLISH} "Welcome to ${PRODUCTNAME}"
LangString kaleoWelcomeText ${LANG_ENGLISH} "${PRODUCTNAME} replaces your taskbar with a dock. It installs just for you and doesn't change Windows. Close it any time and your taskbar is back."
LangString kaleoFinishTitle ${LANG_ENGLISH} "${PRODUCTNAME} is installed"
LangString kaleoFinishText ${LANG_ENGLISH} "Click Finish to close this window."
LangString kaleoRun ${LANG_ENGLISH} "Run ${PRODUCTNAME}"
LangString kaleoGettingReady ${LANG_ENGLISH} "Getting ${PRODUCTNAME} ready"
LangString kaleoPuttingBack ${LANG_ENGLISH} "Putting your taskbar and Do Not Disturb back"
LangString appRunning ${LANG_ENGLISH} "${PRODUCTNAME} is running. Quit it from its menu, then try again."
LangString noPermissionToCloseApp ${LANG_ENGLISH} "${PRODUCTNAME} couldn't be closed. Quit it from its menu, then try again."
LangString appRunningOkKill ${LANG_ENGLISH} "${PRODUCTNAME} is running.$\nClick OK to close it. Your taskbar comes back."
LangString createDesktop ${LANG_ENGLISH} "Create a desktop shortcut"
LangString failedToKillApp ${LANG_ENGLISH} "${PRODUCTNAME} couldn't be closed. Quit it from its menu, then try again."
LangString installingWebview2 ${LANG_ENGLISH} "Installing WebView2..."
LangString webview2AbortError ${LANG_ENGLISH} "WebView2 couldn't be installed, and ${PRODUCTNAME} needs it. Run the installer again."
LangString webview2DownloadError ${LANG_ENGLISH} "WebView2 couldn't be downloaded: $Webview2DownloadResult"
LangString webview2DownloadSuccess ${LANG_ENGLISH} "WebView2 installer downloaded"
LangString webview2Downloading ${LANG_ENGLISH} "Downloading the WebView2 installer..."
LangString webview2InstallError ${LANG_ENGLISH} "WebView2 couldn't be installed (exit code $Webview2InstallExitCode)"
LangString webview2InstallSuccess ${LANG_ENGLISH} "WebView2 installed"
LangString deleteAppData ${LANG_ENGLISH} "Also remove my settings"
