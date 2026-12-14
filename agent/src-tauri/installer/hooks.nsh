; NSIS hooks of the Aisana installer (Tauri "installerHooks").
;
; Windows Firewall: the phone has to reach the agent over Wi-Fi. A rule for the program (any port) on private AND public
; networks is added, because a Wi-Fi hotspot (of the PC or of another phone) is a "public" network for Windows. The change needs
; administrator rights, so Windows asks once (UAC); if it is refused, the installation goes on and the hint in the Phone tab
; shows the same command later.

; T48.3a: the program was "Decka" before 0.80.0. An update installs "Aisana" next to it, so what points at the old copy
; moves over. An update never creates shortcuts: a shortcut the user had is made anew under the new name.
!macro AISANA_MOVE_SHORTCUT FOLDER
  ${If} ${FileExists} "${FOLDER}\Decka.lnk"
    CreateShortcut "${FOLDER}\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "${FOLDER}\${PRODUCTNAME}.lnk"
    Delete "${FOLDER}\Decka.lnk"
  ${EndIf}
!macroend

; T59.3a: shortcuts only on a first install. An update passes `/NS` (Aisana-Setup in update mode, and the built-in
; updater through `installerArgs`, which also passes `/UPDATE`): the template then neither creates nor restores the
; desktop and Start menu shortcuts, so one the user removed stays removed.

; T37.5: the language of the installer is remembered after a silent install (`/S`) too; until now only the pages saved
; it, and the first update from the program asked for a language.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "${MANUPRODUCTKEY}" "Installer Language" $LANGUAGE

  !insertmacro AISANA_MOVE_SHORTCUT "$SMPROGRAMS"
  !insertmacro AISANA_MOVE_SHORTCUT "$DESKTOP"
  ReadRegStr $R9 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Decka"
  ${If} $R9 != ""
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe" --minimized'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Decka"
  ${EndIf}
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Decka"
  DeleteRegKey HKCU "${MANUKEY}\Decka"
  ; Only the old program: its folder also holds the data (ai, logs, lyrics, updates, voice-training, tools).
  ${If} $INSTDIR != "$LOCALAPPDATA\Decka"
    Delete "$LOCALAPPDATA\Decka\decka-agent.exe"
  ${EndIf}

  ExecShellWait "runas" "$SYSDIR\cmd.exe" '/c netsh advfirewall firewall delete rule name="Decka" & netsh advfirewall firewall delete rule name="Aisana" & netsh advfirewall firewall add rule name="Aisana" dir=in action=allow program="$INSTDIR\${MAINBINARYNAME}.exe" enable=yes profile=private,public' SW_HIDE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecShellWait "runas" "$SYSDIR\cmd.exe" '/c netsh advfirewall firewall delete rule name="Aisana"' SW_HIDE
!macroend
