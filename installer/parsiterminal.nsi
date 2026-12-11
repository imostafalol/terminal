; Parsi Terminal installer (NSIS, per-user, no admin rights needed)
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma

!define APPNAME "Parsi Terminal"
!define APPEXE "parsiterminal.exe"
!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!ifndef ARCH
  !define ARCH "x64"
!endif
!ifndef EXEPATH
  !define EXEPATH "..\target\x86_64-pc-windows-gnu\release\parsiterminal.exe"
!endif
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Parsi Terminal"

Name "${APPNAME}"
OutFile "..\dist\ParsiTerminal-Setup-${VERSION}-${ARCH}.exe"
InstallDir "$LOCALAPPDATA\Programs\Parsi Terminal"
InstallDirRegKey HKCU "Software\Parsi Terminal" "InstallDir"
RequestExecutionLevel user
BrandingText "Parsi Terminal ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Parsi Terminal"
VIAddVersionKey "FileDescription" "Parsi Terminal Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

Function .onInit
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "Parsi Terminal needs Windows 10 (version 1809) or newer."
    Abort
  ${EndIf}
!if "${ARCH}" == "x64"
  ${IfNot} ${IsNativeAMD64}
    MessageBox MB_ICONSTOP "This is the 64-bit (x64) installer. Please download the x86 or arm64 installer for this PC."
    Abort
  ${EndIf}
!else if "${ARCH}" == "arm64"
  ${IfNot} ${IsNativeARM64}
    MessageBox MB_ICONSTOP "This is the ARM64 installer. Please download the x64 or x86 installer for this PC."
    Abort
  ${EndIf}
!endif
FunctionEnd

!define MUI_ICON "..\assets\parsiterminal.ico"
!define MUI_UNICON "..\assets\parsiterminal.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Welcome to Parsi Terminal"
!define MUI_WELCOMEPAGE_TEXT "Parsi Terminal is a modern tabbed terminal for Windows with first-class Parsi support.$\r$\n$\r$\nCommand Prompt, PowerShell, WSL, Git Bash, Claude Code, Codex and any other console program run inside it, with Parsi text shaped and ordered correctly.$\r$\n$\r$\nNo administrator rights are needed."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APPEXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Parsi Terminal now"
!define MUI_FINISHPAGE_TEXT "Parsi Terminal is installed.$\r$\n$\r$\nOpen it any time with Ctrl+Alt+T, from the Start menu, by typing parsiterminal in Win+R, or by right-clicking inside a folder."

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Parsi Terminal (required)" SecMain
  SectionIn RO
  ; close a running copy so the file can be replaced
  nsExec::Exec 'taskkill /IM ${APPEXE} /F'
  Sleep 300
  SetOutPath "$INSTDIR"
  File "${EXEPATH}"
  File /oname=LICENSE.txt "..\LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Start menu shortcut with the global launch hotkey Ctrl+Alt+T
  CreateShortCut "$SMPROGRAMS\Parsi Terminal.lnk" "$INSTDIR\${APPEXE}" "" "$INSTDIR\${APPEXE}" 0 SW_SHOWNORMAL CONTROL|ALT|T "Parsi Terminal"

  ; Win+R  ->  parsiterminal
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\${APPEXE}" "" "$INSTDIR\${APPEXE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\${APPEXE}" "Path" "$INSTDIR"
  WriteRegStr HKCU "Software\Parsi Terminal" "InstallDir" "$INSTDIR"

  ; Add/Remove programs
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "Parsi Terminal"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "Mostafa"
  WriteRegStr HKCU "${UNINSTKEY}" "URLInfoAbout" "https://github.com/imostafalol/terminal"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${APPEXE}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortCut "$DESKTOP\Parsi Terminal.lnk" "$INSTDIR\${APPEXE}" "" "$INSTDIR\${APPEXE}" 0
SectionEnd

Section "Open in Parsi Terminal (folder right-click menu)" SecContext
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\Parsi Terminal" "" "Open in Parsi Terminal"
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\Parsi Terminal" "Icon" "$INSTDIR\${APPEXE}"
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\Parsi Terminal\command" "" '"$INSTDIR\${APPEXE}" -d "%V"'
  WriteRegStr HKCU "Software\Classes\Directory\shell\Parsi Terminal" "" "Open in Parsi Terminal"
  WriteRegStr HKCU "Software\Classes\Directory\shell\Parsi Terminal" "Icon" "$INSTDIR\${APPEXE}"
  WriteRegStr HKCU "Software\Classes\Directory\shell\Parsi Terminal\command" "" '"$INSTDIR\${APPEXE}" -d "%V"'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "The Parsi Terminal app, Start menu shortcut (Ctrl+Alt+T) and Win+R command."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Put a Parsi Terminal icon on the desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecContext} "Add 'Open in Parsi Terminal' when you right-click a folder or inside a folder."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  nsExec::Exec 'taskkill /IM ${APPEXE} /F'
  Sleep 300
  Delete "$INSTDIR\${APPEXE}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Parsi Terminal.lnk"
  Delete "$DESKTOP\Parsi Terminal.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\${APPEXE}"
  DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\Parsi Terminal"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\Parsi Terminal"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\Parsi Terminal"
  ; settings and added fonts in %APPDATA%\ParsiTerminal are kept on purpose
SectionEnd
