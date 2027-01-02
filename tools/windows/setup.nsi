; Standard per-user installation. No network or elevated helper.
Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!include "Win\COM.nsh"
Name "Sovushka Cursor"
OutFile "Sovushka-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Sovushka Cursor"
BrandingText "Sovushka Cursor"
VIProductVersion "0.11.1.0"
VIAddVersionKey "ProductName" "Sovushka Cursor"
VIAddVersionKey "CompanyName" "Comrade Sovia"
VIAddVersionKey "FileDescription" "Sovushka Cursor Setup"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Comrade Sovia"
VIAddVersionKey "FileVersion" "0.11.1.0"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SovushkaCursor"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "Install Sovushka Cursor for your Windows account.$\r$\n$\r$\nThe owl follows your mouse and stays in the notification area. Right-click its icon for Settings, Pause and Quit.$\r$\n$\r$\nYou can enable Start at sign-in and update reminders from that menu. Each update needs your approval."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Sovushka.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start Sovushka Cursor"
!define MUI_FINISHPAGE_TEXT "Find the owl in the notification area. Windows may put it under Show hidden icons.$\r$\n$\r$\nRight-click the owl and select Start at sign-in to open it automatically next time."
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro CheckRunning
    ; A verified update launches Setup before asking the running copy to quit.
    ; Give that copy a moment to release the executable. Never kill a process.
    StrCpy $1 40
    waitForExit:
    FindWindow $0 "Sovushka.Settings.1"
    StrCmp $0 0 continue
    Sleep 100
    IntOp $1 $1 - 1
    IntCmp $1 0 stillOpen stillOpen waitForExit
    stillOpen:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Quit Sovushka from the notification area, then choose Retry." /SD IDCANCEL IDRETRY waitForExit
    SetErrorLevel 1
    Abort
    continue:
!macroend

Function .onInit
    ${IfNot} ${RunningX64}
    ${OrIfNot} ${AtLeastWin10}
        MessageBox MB_OK|MB_ICONSTOP "Windows 10 or later on an x64 computer is required." /SD IDOK
        SetErrorLevel 1
        Abort
    ${EndIf}
    !insertmacro CheckRunning
FunctionEnd

Function un.onInit
    !insertmacro CheckRunning
FunctionEnd

Section
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File "payload\Sovushka.exe"
    File "payload\LICENSE"
    File "payload\MODEL-LICENSE.md"
    File "payload\README.md"
    File "payload\SHA256.txt"
    SetOutPath "$INSTDIR\licenses"
    File "payload\licenses\llvm.txt"
    File "payload\licenses\rust-library.html"
    File "payload\licenses\rust.txt"
    File "payload\licenses\windows-rs.txt"
    File "payload\licenses\updates.txt"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Sovushka Cursor.lnk" "$INSTDIR\Sovushka.exe"
    WriteRegStr HKCU "${KEY}" "DisplayName" "Sovushka Cursor"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.11.1"
    WriteRegStr HKCU "${KEY}" "Publisher" "Comrade Sovia"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Sovushka.exe"
    WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

; The portable build can also create a login shortcut. Keep it when it
; points elsewhere, and leave unreadable shortcuts alone.
Function un.RemoveOwnedLink
    Pop $4
    IfFileExists "$4" 0 done
    !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
    ${If} $0 P<> 0
        ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
        ${If} $1 P<> 0
            ${IPersistFile::Load} $1 '("$4",${STGM_READ}).r2'
            ${If} $2 = 0
                ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,4).r2'
                ${If} $2 = 0
                ${AndIf} $3 == "$INSTDIR\Sovushka.exe"
                    Delete "$4"
                ${EndIf}
            ${EndIf}
            ${IUnknown::Release} $1 ""
        ${EndIf}
        ${IUnknown::Release} $0 ""
    ${EndIf}
    done:
FunctionEnd

Section "Uninstall"
    SetShellVarContext current
    Push "$SMPROGRAMS\Sovushka Cursor.lnk"
    Call un.RemoveOwnedLink
    Push "$SMSTARTUP\Sovushka Cursor.lnk"
    Call un.RemoveOwnedLink
    Delete "$INSTDIR\Sovushka.exe"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\MODEL-LICENSE.md"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\SHA256.txt"
    Delete "$INSTDIR\licenses\llvm.txt"
    Delete "$INSTDIR\licenses\rust-library.html"
    Delete "$INSTDIR\licenses\rust.txt"
    Delete "$INSTDIR\licenses\windows-rs.txt"
    Delete "$INSTDIR\licenses\updates.txt"
    RMDir "$INSTDIR\licenses"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${KEY}"
SectionEnd
