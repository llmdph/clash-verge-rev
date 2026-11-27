Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2

SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"

!ifndef VERSION
  !define VERSION "2.6.0"
!endif
!ifndef VI_VERSION
  !define VI_VERSION "${VERSION}.0"
!endif
!ifndef STAGE_DIR
  !error "STAGE_DIR must be defined"
!endif
!ifndef OUT_FILE
  !error "OUT_FILE must be defined"
!endif
!ifndef ICON_FILE
  !error "ICON_FILE must be defined"
!endif

!define APP_NAME "Clash Verge GPUI"
!define APP_EXE "clash-verge-gpui.exe"
!define PUBLISHER "Clash Verge Rev"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\ClashVergeGPUI"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define INET_KEY "Software\Microsoft\Windows\CurrentVersion\Internet Settings"
!define PAC_URL "http://127.0.0.1:33331/pac"

Name "${APP_NAME} ${VERSION}"
BrandingText "${APP_NAME} ${VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user

VIProductVersion "${VI_VERSION}"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright (C) ${PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

!macro StopRunningApp
  ; Ask the tray host to exit cleanly so system proxy and tray icon are cleaned up first.
  FindWindow $0 "ClashVergeGpuiTray" ""
  ${If} $0 != 0
    SendMessage $0 0x0010 0 0 /TIMEOUT=500
    StrCpy $1 0
    ${While} $1 < 25
      Sleep 100
      FindWindow $0 "ClashVergeGpuiTray" ""
      ${If} $0 == 0
        ${Break}
      ${EndIf}
      IntOp $1 $1 + 1
    ${EndWhile}
    Sleep 300
  ${EndIf}
  nsExec::ExecToLog 'taskkill /F /IM ${APP_EXE} /IM verge-mihomo.exe /IM verge-mihomo-alpha.exe'
  Pop $0
  Sleep 300
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP|MB_OK "This installer requires a 64-bit version of Windows."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Section "Install"
  SetOutPath "$INSTDIR"

  !insertmacro StopRunningApp

  File /r "${STAGE_DIR}\*.*"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  !insertmacro StopRunningApp

  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\verge-mihomo.exe"
  Delete "$INSTDIR\verge-mihomo-alpha.exe"
  Delete "$INSTDIR\*.old"
  Delete "$INSTDIR\.*.new"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir /r "$INSTDIR\resources"
  RMDir "$INSTDIR"

  Delete "$TEMP\clash-verge-gpui-tray-*.ico"

  DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"

  ReadRegStr $0 HKCU "${INET_KEY}" "AutoConfigURL"
  ${If} $0 == "${PAC_URL}"
    DeleteRegValue HKCU "${INET_KEY}" "AutoConfigURL"
    System::Call 'wininet::InternetSetOptionW(p 0, i 39, p 0, i 0)'
    System::Call 'wininet::InternetSetOptionW(p 0, i 37, p 0, i 0)'
  ${EndIf}

  DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
