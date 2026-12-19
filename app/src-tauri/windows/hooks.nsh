; Extra clean-up for the uninstaller. Tauri's stock uninstaller only knows its own
; files and %APPDATA%\<identifier>; this app also writes an autostart entry and keeps
; its profiles in %APPDATA%\display-switcher.

!macro NSIS_HOOK_PREUNINSTALL
  ; Autostart entry written by the app (harmless if missing).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Display Switcher"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; An update runs the uninstaller too: never touch user data then. Silent
  ; uninstalls keep the data as well.
  ${If} $UpdateMode <> 1
    IfSilent +4
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Delete your profiles and settings too?$\n$\n($APPDATA\display-switcher)" IDNO +2
    RMDir /r "$APPDATA\display-switcher"
  ${EndIf}
!macroend
