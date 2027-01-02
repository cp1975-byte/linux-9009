; Windows installer for LINUX-9009 (NSIS). package-windows.sh runs it:
;   makensis -DVERSION=x.y.z -DSRC=<unpacked zip folder> -DOUT=<installer.exe> packaging/installer.nsi
; Installs the stand-alone app, and the plug-ins where every DAW looks for them, for all users, with an uninstaller.
Unicode true
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh

!define NAME "LINUX-9009"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"

Name "${NAME} ${VERSION}"
OutFile "${OUT}"
InstallDir "$PROGRAMFILES64\${NAME}"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "${NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${NAME}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey FileDescription "${NAME} installer"
VIAddVersionKey LegalCopyright "Copyright (C) 2026 cp1975-byte, GPL-3.0-or-later"

!define MUI_ICON "linux9009.ico"
!define MUI_UNICON "linux9009.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_LICENSE "${SRC}/LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TEXT "$(DONE)"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Portuguese"
!insertmacro MUI_LANGUAGE "PortugueseBR"
LangString DONE ${LANG_ENGLISH} "${NAME} is installed. To use it in your DAW, rescan the plug-ins: it is listed as ${NAME}, an instrument. The stand-alone app is in the Start menu."
LangString DONE ${LANG_PORTUGUESE} "O ${NAME} está instalado. Para o usar na sua DAW, volte a procurar os plugins: aparece como ${NAME}, um instrumento. A aplicação está no menu Iniciar."
LangString DONE ${LANG_PORTUGUESEBR} "O ${NAME} está instalado. Para usá-lo na sua DAW, procure os plugins de novo: aparece como ${NAME}, um instrumento. O aplicativo está no menu Iniciar."
LangString NEED ${LANG_ENGLISH} "${NAME} needs 64-bit Windows 10 or 11."
LangString NEED ${LANG_PORTUGUESE} "O ${NAME} precisa do Windows 10 ou 11 de 64 bits."
LangString NEED ${LANG_PORTUGUESEBR} "O ${NAME} precisa do Windows 10 ou 11 de 64 bits."

Function .onInit
  SetShellVarContext all
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(NEED)" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Function un.onInit
  SetShellVarContext all
  SetRegView 64
FunctionEnd

Section "Stand-alone app"
  SetOutPath "$INSTDIR"
  File "${SRC}/${NAME}.exe"
  CreateShortCut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${NAME}.exe"
SectionEnd

Section "VST3"
  SetOutPath "$COMMONFILES64\VST3\${NAME}.vst3\Contents\x86_64-win"
  File "${SRC}/${NAME}.vst3/Contents/x86_64-win/${NAME}.vst3"
SectionEnd

Section "CLAP"
  SetOutPath "$COMMONFILES64\CLAP"
  File "${SRC}/${NAME}.clap"
SectionEnd

; the licences and the uninstaller
Section "-common"
  SetOutPath "$INSTDIR"
  File "${SRC}/LICENSE"
  File "${SRC}/README.md"
  File "${SRC}/LICENSE-LiberationSans.txt"
  File "${SRC}/AUDIOREALISM-README.txt"
  ; the sample set that versions before 2.6.0 installed here
  RMDir /r "$INSTDIR\rob-roy-909"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "${UNINST}" DisplayName "${NAME}"
  WriteRegStr HKLM "${UNINST}" DisplayVersion "${VERSION}"
  WriteRegStr HKLM "${UNINST}" DisplayIcon "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "${UNINST}" Publisher "cp1975-byte"
  WriteRegStr HKLM "${UNINST}" URLInfoAbout "https://github.com/cp1975-byte/linux-9009"
  WriteRegStr HKLM "${UNINST}" UninstallString '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINST}" QuietUninstallString '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINST}" NoModify 1
  WriteRegDWORD HKLM "${UNINST}" NoRepair 1
SectionEnd

; Banks and exports in the person's own folder are never touched.
Section "Uninstall"
  RMDir /r "$COMMONFILES64\VST3\${NAME}.vst3"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$INSTDIR\${NAME}.exe"
  Delete "$COMMONFILES64\CLAP\${NAME}.clap"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE-LiberationSans.txt"
  RMDir /r "$INSTDIR\rob-roy-909"
  Delete "$INSTDIR\AUDIOREALISM-README.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${UNINST}"
SectionEnd
