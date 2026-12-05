; Installateur NSIS du Citizen Launcher (sans droits administrateur).
Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "3.0.0"
!endif
Name "Citizen Launcher"
OutFile "..\target\release\CitizenLauncher-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\CitizenLauncher"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Citizen Launcher ${VERSION}"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\CitizenLauncher.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Lancer le Citizen Launcher"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "French"

Section "Citizen Launcher"
  ; ferme le launcher s'il est ouvert pour pouvoir le remplacer
  nsExec::Exec 'taskkill /IM CitizenLauncher.exe /F'
  SetOutPath "$INSTDIR"
  File "..\target\release\CitizenLauncher.exe"
  File "..\target\release\CitizenInstaller.exe"
  WriteUninstaller "$INSTDIR\Desinstaller.exe"
  CreateDirectory "$SMPROGRAMS\Citizen"
  CreateShortcut "$SMPROGRAMS\Citizen\Citizen Launcher.lnk" "$INSTDIR\CitizenLauncher.exe"
  CreateShortcut "$SMPROGRAMS\Citizen\Désinstaller Citizen Launcher.lnk" "$INSTDIR\Desinstaller.exe"
  CreateShortcut "$DESKTOP\Citizen Launcher.lnk" "$INSTDIR\CitizenLauncher.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher" "DisplayName" "Citizen Launcher"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher" "Publisher" "Citizen"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher" "DisplayIcon" "$INSTDIR\CitizenLauncher.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher" "UninstallString" "$\"$INSTDIR\Desinstaller.exe$\""
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher" "NoModify" 1
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /IM CitizenLauncher.exe /F'
  Delete "$INSTDIR\CitizenLauncher.exe"
  Delete "$INSTDIR\CitizenInstaller.exe"
  Delete "$INSTDIR\Desinstaller.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\Citizen Launcher.lnk"
  RMDir /r "$SMPROGRAMS\Citizen"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CitizenLauncher"
  ; Les jeux, mods et sauvegardes des joueurs (%APPDATA%\.citizen) sont conservés volontairement.
SectionEnd
