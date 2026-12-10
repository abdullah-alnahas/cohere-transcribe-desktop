; NSIS installer for Cohere Transcribe (Spec 15). Per-user install:
; Start-Menu + desktop shortcuts (Spec 14 icon.ico), uninstaller.
; Build on Windows: packaging\windows\build-windows.ps1 (needs NSIS).
Unicode true
!include "MUI2.nsh"

!define APPNAME "Cohere Transcribe"
!define APPEXE "cohere-transcribe-desktop.exe"
!define PUBLISHER "cohere-transcribe-desktop contributors"

Name "${APPNAME}"
OutFile "..\..\dist\cohere-transcribe-desktop-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\CohereTranscribe"
InstallDirRegKey HKCU "Software\CohereTranscribe" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "..\..\assets\icon\icon.ico"
!define MUI_UNICON "..\..\assets\icon\icon.ico"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install"
  SetOutPath "$INSTDIR"
  ; Binary staged by build-windows.ps1 next to this script's dist dir.
  File "..\..\dist\windows\${APPEXE}"
  File "..\..\assets\fonts\OFL-Inter.txt"
  File "..\..\assets\fonts\OFL-NotoSansArabic.txt"
  File "..\..\assets\fonts\OFL-IBMPlexSansArabic.txt"
  File "..\..\assets\icon\icon.ico"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\CohereTranscribe" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\CohereTranscribe" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "Software\CohereTranscribe" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "Software\CohereTranscribe" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "Software\CohereTranscribe" "NoModify" 1
  WriteRegDWORD HKCU "Software\CohereTranscribe" "NoRepair" 1
  CreateDirectory "$SMPROGRAMS\Cohere Transcribe"
  CreateShortcut "$SMPROGRAMS\Cohere Transcribe\Cohere Transcribe.lnk" \
    "$INSTDIR\${APPEXE}" "" "$INSTDIR\icon.ico" 0
  CreateShortcut "$SMPROGRAMS\Cohere Transcribe\Uninstall.lnk" \
    "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0
  CreateShortcut "$DESKTOP\Cohere Transcribe.lnk" \
    "$INSTDIR\${APPEXE}" "" "$INSTDIR\icon.ico" 0
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Cohere Transcribe.lnk"
  Delete "$SMPROGRAMS\Cohere Transcribe\Cohere Transcribe.lnk"
  Delete "$SMPROGRAMS\Cohere Transcribe\Uninstall.lnk"
  RMDir "$SMPROGRAMS\Cohere Transcribe"
  Delete "$INSTDIR\${APPEXE}"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$INSTDIR\OFL-Inter.txt"
  Delete "$INSTDIR\OFL-NotoSansArabic.txt"
  Delete "$INSTDIR\OFL-IBMPlexSansArabic.txt"
  Delete "$INSTDIR\icon.ico"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\CohereTranscribe"
SectionEnd
