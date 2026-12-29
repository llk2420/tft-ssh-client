Unicode true
!include LogicLib.nsh
Name "Sonda"
OutFile "Sonda-Instalador.exe"
InstallDir "$LOCALAPPDATA\Programs\Sonda"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "../src-tauri/icons/icon.ico"
UninstallIcon "../src-tauri/icons/icon.ico"
LoadLanguageFile "${NSISDIR}/Contrib/Language files/PortugueseBR.nlf"
VIProductVersion "0.1.0.0"
VIAddVersionKey "ProductName" "Sonda"
VIAddVersionKey "FileDescription" "Instalador da Sonda"
VIAddVersionKey "FileVersion" "0.1.0"
VIAddVersionKey "LegalCopyright" "Uso pessoal"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
!define U "Software\Microsoft\Windows\CurrentVersion\Uninstall\Sonda"
Section
  SetOutPath $INSTDIR
  ClearErrors
  File "../target-win/x86_64-pc-windows-gnu/release/sonda.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "Feche a Sonda e rode o instalador de novo." /SD IDOK
    Abort
  ${EndIf}
  File "../target-win/x86_64-pc-windows-gnu/release/WebView2Loader.dll"
  File "../LICENCAS.txt"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Sonda.lnk" "$INSTDIR\sonda.exe"
  CreateShortcut "$DESKTOP\Sonda.lnk" "$INSTDIR\sonda.exe"
  WriteRegStr HKCU "${U}" "DisplayName" "Sonda"
  WriteRegStr HKCU "${U}" "DisplayVersion" "0.1.0"
  WriteRegStr HKCU "${U}" "DisplayIcon" "$INSTDIR\sonda.exe"
  WriteRegStr HKCU "${U}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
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
  Delete "$INSTDIR\sonda.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENCAS.txt"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Sonda.lnk"
  Delete "$DESKTOP\Sonda.lnk"
  DeleteRegKey HKCU "${U}"
SectionEnd
