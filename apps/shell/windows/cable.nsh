; The page that offers VB-CABLE, which apps need to hear the phone. Its author lets other installers
; carry the unchanged package, as long as they name where it comes from and that it is donationware:
; https://vb-audio.com/Services/licensing.htm

!define DEVICE_ENUMERATOR "{BCDE0395-E52F-467C-8E3D-C4579291692E}"
!define IDEVICE_ENUMERATOR "{A95664D2-9614-4F35-A746-DE8DB63617E6}"
; Undocumented, but the only way to choose a default device, and the same in every Windows since 7.
!define POLICY_CONFIG "{870AF99C-171D-4F9E-AF0D-E63DF40C2BC9}"
!define IPOLICY_CONFIG "{F8679F50-850A-41CF-9C72-430F290290C8}"

; Kinds and roles of default devices, as Windows numbers them.
!define OUTPUT 0
!define INPUT 1
!define CONSOLE 0
!define MULTIMEDIA 1
!define CALLS 2

Var CableChoice
Var CableStatus
Var Output
Var CallOutput
Var Input
Var CallInput

Page custom CablePage CablePageLeave
; The app is installed by now, so the finish page has nothing to go back to.
!define MUI_PAGE_CUSTOMFUNCTION_SHOW DisableBack

; Pushes whether VB-CABLE is installed, 1 or 0.
Function CableInstalled
  ; Its entry among the installed apps: the driver's own keys stay behind when it is removed.
  ReadRegStr $0 HKLM "${WINDOWSUNINSTKEY}\VB:VBCABLE {87459874-1236-4469}" "UninstallString"
  ${If} $0 == ""
    Push 0
  ${Else}
    Push 1
  ${EndIf}
FunctionEnd

; Puts the id of the default device in RESULT, empty if there is none.
!macro DefaultDevice KIND ROLE RESULT
  StrCpy ${RESULT} ""
  System::Call 'ole32::CoCreateInstance(g "${DEVICE_ENUMERATOR}", p 0, i 1, g "${IDEVICE_ENUMERATOR}", *p .r1) i .r0'
  ${If} $0 = 0
    System::Call '$1->4(i ${KIND}, i ${ROLE}, *p .r2) i .r0' ; GetDefaultAudioEndpoint
    ${If} $0 = 0
      System::Call '$2->5(*p .r3) i .r0' ; GetId
      ${If} $0 = 0
        System::Call 'kernel32::lstrcpynW(w .r4, p r3, i ${NSIS_MAX_STRLEN})'
        StrCpy ${RESULT} $4
        System::Call 'ole32::CoTaskMemFree(p r3)'
      ${EndIf}
      System::Call '$2->2()' ; Release
    ${EndIf}
    System::Call '$1->2()'
  ${EndIf}
!macroend

!macro SetDefaultDevice ROLE DEVICE
  ${If} ${DEVICE} != ""
    System::Call 'ole32::CoCreateInstance(g "${POLICY_CONFIG}", p 0, i 1, g "${IPOLICY_CONFIG}", *p .r1) i .r0'
    ${If} $0 = 0
      System::Call '$1->13(w "${DEVICE}", i ${ROLE}) i .r0' ; SetDefaultEndpoint
      System::Call '$1->2()'
    ${EndIf}
  ${EndIf}
!macroend

Function RememberDefaultDevices
  !insertmacro DefaultDevice ${OUTPUT} ${CONSOLE} $Output
  !insertmacro DefaultDevice ${OUTPUT} ${CALLS} $CallOutput
  !insertmacro DefaultDevice ${INPUT} ${CONSOLE} $Input
  !insertmacro DefaultDevice ${INPUT} ${CALLS} $CallInput
FunctionEnd

; Windows makes a new device the default one, and then the speakers and the microphone that were in
; use go silent.
Function RestoreDefaultDevices
  ; The cable's devices appear a moment after its setup ends.
  ${For} $5 1 20
    !insertmacro DefaultDevice ${OUTPUT} ${CONSOLE} $6
    ${If} $6 != $Output
      ${Break}
    ${EndIf}
    Sleep 250
  ${Next}
  Sleep 1000

  !insertmacro SetDefaultDevice ${CONSOLE} $Output
  !insertmacro SetDefaultDevice ${MULTIMEDIA} $Output
  !insertmacro SetDefaultDevice ${CALLS} $CallOutput
  !insertmacro SetDefaultDevice ${CONSOLE} $Input
  !insertmacro SetDefaultDevice ${MULTIMEDIA} $Input
  !insertmacro SetDefaultDevice ${CALLS} $CallInput
FunctionEnd

Function DisableBack
  GetDlgItem $0 $HWNDPARENT 3
  EnableWindow $0 0
FunctionEnd

Function CablePage
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  Call CableInstalled
  Pop $0
  ${If} $0 = 1
    Abort
  ${EndIf}

  !insertmacro MUI_HEADER_TEXT "Microphone" "Let the apps on this computer hear your phone."
  Call DisableBack
  GetDlgItem $0 $HWNDPARENT 2 ; Cancel
  EnableWindow $0 0
  nsDialogs::Create 1018
  Pop $0

  ${NSD_CreateLabel} 0 0 100% 36u "To use the phone as a microphone, Windows needs a virtual audio cable. ${PRODUCTNAME} works with VB-CABLE, a driver by VB-Audio. You do not need it to hear the computer on your phone."
  Pop $0
  ${NSD_CreateCheckbox} 0 42u 100% 12u "&Install VB-CABLE"
  Pop $CableChoice
  ${NSD_CreateLabel} 12u 57u -12u 27u "VB-CABLE is a donationware, all participations are welcome. Professional use needs a licence from VB-Audio."
  Pop $0
  ${NSD_CreateLink} 12u 86u -12u 10u "www.vb-cable.com"
  Pop $0
  ${NSD_OnClick} $0 CableSite
  ${NSD_CreateLabel} 0 108u 100% 24u ""
  Pop $CableStatus

  nsDialogs::Show
FunctionEnd

Function CableSite
  Pop $0
  ; Through Explorer, so that the browser does not run as administrator.
  Exec '"$WINDIR\explorer.exe" "https://www.vb-cable.com"'
FunctionEnd

Function CablePageLeave
  ${NSD_GetState} $CableChoice $0
  ${If} $0 <> ${BST_CHECKED}
    Return
  ${EndIf}

  ${NSD_SetText} $CableStatus "Installing VB-CABLE. This can take a minute, and Windows may ask you to allow it."
  EnableWindow $CableChoice 0
  GetDlgItem $0 $HWNDPARENT 1
  EnableWindow $0 0

  InitPluginsDir
  SetOutPath "$PLUGINSDIR\vb-cable"
  File "$%VB_CABLE%/*"
  Call RememberDefaultDevices
  ExecWait '"$PLUGINSDIR\vb-cable\VBCABLE_Setup_x64.exe" -i -h'
  SetOutPath $INSTDIR

  GetDlgItem $0 $HWNDPARENT 1
  EnableWindow $0 1

  Call CableInstalled
  Pop $0
  ${If} $0 = 1
    Call RestoreDefaultDevices
  ${Else}
    MessageBox MB_ICONEXCLAMATION "VB-CABLE was not installed. ${PRODUCTNAME} works without it, except for the microphone. You can install it later from www.vb-cable.com."
  ${EndIf}
FunctionEnd
