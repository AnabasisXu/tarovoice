; QingYu (TaroBird Voice) — Per-user NSIS Installer (Apache-2.0)
Unicode True
!include "MUI2.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "0.6.2"
!endif

Name "清语 · QingYu ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\QingYuIME"
InstallDirRegKey HKCU "Software\QingYuIME" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\QingYu.exe"
!define MUI_FINISHPAGE_RUN_TEXT "启动 清语 · QingYu"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENSE_FILE}"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Japanese"

Function .onInit
  StrCpy $1 0
  CheckRunningInstall:
    FindWindow $0 "QingYuSystemTrayWindow" ""
    StrCmp $0 0 NotRunningInstall
    IfSilent 0 InteractiveRunningInstall
      IntOp $1 $1 + 1
      IntCmp $1 75 AbortSilentInstall WaitRunningInstall AbortSilentInstall
      WaitRunningInstall:
        Sleep 200
        Goto CheckRunningInstall
      AbortSilentInstall:
        SetErrorLevel 2
        Abort
    InteractiveRunningInstall:
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "检测到清语输入法正在运行。请先从系统托盘退出清语，再点击「重试」继续安装。" IDRETRY CheckRunningInstall
      Abort
  NotRunningInstall:
FunctionEnd

Function un.onInit
  CheckRunningUninstall:
    FindWindow $0 "QingYuSystemTrayWindow" ""
    StrCmp $0 0 NotRunningUninstall
    IfSilent 0 +3
      SetErrorLevel 2
      Abort
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "检测到清语输入法正在运行。请先从系统托盘退出清语，再点击「重试」继续卸载。" IDRETRY CheckRunningUninstall
    Abort
  NotRunningUninstall:
FunctionEnd

Section "QingYu (必需)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /r "${STAGE_DIR}\*.*"

  CreateDirectory "$SMPROGRAMS\QingYu"
  CreateShortcut "$SMPROGRAMS\QingYu\清语 · QingYu.lnk" "$INSTDIR\QingYu.exe" "" "$INSTDIR\qingyu.ico" 0
  CreateShortcut "$SMPROGRAMS\QingYu\卸载 清语.lnk" "$INSTDIR\Uninstall.exe"

  WriteRegStr HKCU "Software\QingYuIME" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "DisplayName" "清语 · QingYu (TaroBird Voice)"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "Publisher" "TaroBird / cloveric"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "DisplayIcon" "$INSTDIR\QingYu.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME" "NoRepair" 1

  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "创建桌面快捷方式" SecDesktop
  CreateShortcut "$DESKTOP\清语 · QingYu.lnk" "$INSTDIR\QingYu.exe" "" "$INSTDIR\qingyu.ico" 0
SectionEnd

Section "Uninstall"
  ; Remove autostart entry if registered by user.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "QingYuLocalASR"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "QingYuIME"

  Delete "$DESKTOP\清语 · QingYu.lnk"
  RMDir /r "$SMPROGRAMS\QingYu"

  Delete "$INSTDIR\QingYu.exe"
  Delete "$INSTDIR\qingyu-cli.exe"
  Delete "$INSTDIR\qingyu_local_win.py"
  Delete "$INSTDIR\qingyu.ico"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\QingYuIME"
  DeleteRegKey HKCU "Software\QingYuIME"
SectionEnd
