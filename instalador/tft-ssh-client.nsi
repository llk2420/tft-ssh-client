Unicode true
!include LogicLib.nsh
!include FileFunc.nsh
!define NOME "Twenty-four Twenty SSH Client"
!define CURTO "TFT SSH Client"
!define VERSAO "0.3.0"
!define EXE "tft-ssh-client.exe"
!define DESINST "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define ALVO "../target-win/x86_64-pc-windows-gnu/release"
Name "${NOME}"
OutFile "TFT-SSH-Client-Instalador.exe"
InstallDir "$LOCALAPPDATA\Programs\${CURTO}"
InstallDirRegKey HKCU "${DESINST}\${CURTO}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "../src-tauri/icons/icon.ico"
UninstallIcon "../src-tauri/icons/icon.ico"
LoadLanguageFile "${NSISDIR}/Contrib/Language files/PortugueseBR.nlf"
VIProductVersion "${VERSAO}.0"
VIAddVersionKey "ProductName" "${NOME}"
VIAddVersionKey "FileDescription" "Instalador do ${CURTO}"
VIAddVersionKey "FileVersion" "${VERSAO}"
VIAddVersionKey "LegalCopyright" "Uso pessoal"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
  ; Tira o programa antigo (Sonda 0.1.0). Os dados salvos ficam em outra pasta e continuam valendo.
  ReadRegStr $1 HKCU "${DESINST}\Sonda" "DisplayIcon"
  ${If} $1 != ""
    ${GetParent} "$1" $2
    Delete "$2\sonda.exe"
    ${If} ${FileExists} "$2\sonda.exe"
      MessageBox MB_OK|MB_ICONEXCLAMATION "Feche a Sonda, que é a versão antiga, e rode o instalador de novo." /SD IDOK
      SetErrorLevel 2
      Abort
    ${EndIf}
  ${EndIf}
  SetOutPath $INSTDIR
  ClearErrors
  File "/oname=${EXE}" "${ALVO}/sonda.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "Feche o ${CURTO} e rode o instalador de novo." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  File "${ALVO}/WebView2Loader.dll"
  File "../LICENCAS.txt"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${NOME}.lnk" "$INSTDIR\${EXE}"
  CreateShortcut "$DESKTOP\${CURTO}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${DESINST}\${CURTO}" "DisplayName" "${NOME}"
  WriteRegStr HKCU "${DESINST}\${CURTO}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${DESINST}\${CURTO}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${DESINST}\${CURTO}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${DESINST}\${CURTO}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  ${If} $1 != ""
    ${If} $2 != $INSTDIR
      Delete "$2\WebView2Loader.dll"
      Delete "$2\LICENCAS.txt"
      Delete "$2\desinstalar.exe"
      RMDir "$2"
    ${EndIf}
    Delete "$SMPROGRAMS\Sonda.lnk"
    Delete "$DESKTOP\Sonda.lnk"
    DeleteRegKey HKCU "${DESINST}\Sonda"
  ${EndIf}
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    MessageBox MB_OK|MB_ICONINFORMATION "Falta o WebView2 da Microsoft, que normalmente já vem no Windows. Instale por: developer.microsoft.com/microsoft-edge/webview2" /SD IDOK
  ${EndIf}
SectionEnd
Section "Uninstall"
  ; os hosts salvos em %LOCALAPPDATA%\br.sonda.app ficam
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENCAS.txt"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NOME}.lnk"
  Delete "$DESKTOP\${CURTO}.lnk"
  DeleteRegKey HKCU "${DESINST}\${CURTO}"
SectionEnd
