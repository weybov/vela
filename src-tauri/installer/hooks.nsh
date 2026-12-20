!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\VelaURL"
    DeleteRegKey HKCU "Software\Classes\VelaHTML"
    DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Vela"
    DeleteRegValue HKCU "Software\RegisteredApplications" "Vela"
    DeleteRegValue HKCU "Software\Classes\.htm\OpenWithProgids" "VelaHTML"
    DeleteRegValue HKCU "Software\Classes\.html\OpenWithProgids" "VelaHTML"
    DeleteRegValue HKCU "Software\Classes\.shtml\OpenWithProgids" "VelaHTML"
    DeleteRegValue HKCU "Software\Classes\.xhtml\OpenWithProgids" "VelaHTML"
    DeleteRegValue HKCU "Software\Classes\.svg\OpenWithProgids" "VelaHTML"
    DeleteRegValue HKCU "Software\Classes\.webp\OpenWithProgids" "VelaHTML"
    DeleteRegValue HKCU "Software\Classes\.pdf\OpenWithProgids" "VelaHTML"
  ${EndIf}
!macroend
