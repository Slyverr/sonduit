; The phone connects to the host, so the firewall has to let it in. On every kind of network, since
; Windows calls most home networks public, but only from private addresses: the same network, or a
; VPN. 100.64.0.0/10 is what Tailscale and the like give out.
!define PRIVATE_ADDRESSES "localsubnet,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,100.64.0.0/10,fc00::/7"

!macro StopHost
  ; A running host cannot be replaced or removed.
  nsExec::Exec 'taskkill /F /IM sonduit.exe'
  Pop $0
!macroend

!macro RemoveFirewallRule
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Sonduit"'
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro StopHost
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro RemoveFirewallRule
  nsExec::Exec 'netsh advfirewall firewall add rule name="Sonduit" dir=in action=allow program="$INSTDIR\sonduit.exe" remoteip=${PRIVATE_ADDRESSES} profile=any'
  Pop $0
!macroend

!macro NSIS_HOOK_PREFINISHPAGE
  !include "${TAURIDIR}/windows/cable.nsh"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro StopHost
  !insertmacro RemoveFirewallRule
!macroend
