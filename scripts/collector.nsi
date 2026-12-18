Unicode True
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\sk.ggxc3.collector"

Name "Collector ${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\sk.ggxc3.collector"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Collector"
VIAddVersionKey "CompanyName" "ggxc3"
VIAddVersionKey "FileDescription" "Inštalácia Collectora pre Windows x64"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "ggxc3"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEPAGE_TITLE "Inštalácia Collectora ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Nainštaluje sa Collector s aplikáciami 100mscript a XML → CSV. Program otvoríš cez ponuku Štart.$\r$\n$\r$\nPriečinok pre tohto používateľa$\r$\n$INSTDIR$\r$\n$\r$\nPred inštaláciou zatvor spustený Collector aj oba nástroje."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Collector.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Spustiť Collector"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Slovak"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Collector vyžaduje 64-bitový Windows." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Collector"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /r "${STAGE}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Collector.lnk" "$INSTDIR\Collector.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "Collector"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "Publisher" "ggxc3"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\Collector.exe"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${APPKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Collector.lnk"
  DeleteRegKey HKCU "${APPKEY}"
  ; Leave updates shared with the portable edition, settings and user files alone.
  !include "${FILELIST}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
