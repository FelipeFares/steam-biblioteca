; Até a 1.0.0 o app se chamava "Minha estante Steam". O instalador reconhece a versão anterior pelo
; nome; sem isto, o app antigo ficaria instalado ao lado do novo. O app continua na mesma pasta,
; para um atalho fixado na barra de tarefas não quebrar.

!define NOME_ANTIGO "Minha estante Steam"
!define CHAVE_ANTIGA "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NOME_ANTIGO}"

; Antes das telas; na instalação silenciosa, que não tem telas, logo antes de copiar os arquivos
!define MUI_CUSTOMFUNCTION_GUIINIT UsarPastaAntiga

; Troca a pasta padrão pela do app antigo. Uma pasta escolhida pela pessoa continua valendo.
Function UsarPastaAntiga
  ${If} $INSTDIR == "$LOCALAPPDATA\Minha Estante"
    ReadRegStr $R0 HKCU "${CHAVE_ANTIGA}" "UninstallString"
    ${If} $R0 != ""
      StrCpy $R0 $R0 -1 1 ; sem as aspas
      ${GetParent} $R0 $R0
      ${If} ${FileExists} "$R0\uninstall.exe"
        StrCpy $INSTDIR $R0
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  StrCpy $R1 $INSTDIR
  Call UsarPastaAntiga
  ${If} $INSTDIR != $R1
    SetOutPath $INSTDIR
    RMDir $R1 ; só se estiver vazia
  ${EndIf}
!macroend

!macro RENOMEAR_ATALHO PASTA
  ${If} ${FileExists} "${PASTA}\${NOME_ANTIGO}.lnk"
    ${If} ${FileExists} "${PASTA}\${PRODUCTNAME}.lnk"
      Delete "${PASTA}\${NOME_ANTIGO}.lnk"
    ${Else}
      Rename "${PASTA}\${NOME_ANTIGO}.lnk" "${PASTA}\${PRODUCTNAME}.lnk"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $R0 HKCU "${CHAVE_ANTIGA}" "UninstallString"
  ${If} $R0 != ""
    StrCpy $R1 $R0 -1 1
    ${GetParent} $R1 $R1
    ${If} $R1 == $INSTDIR
      !insertmacro RENOMEAR_ATALHO "$SMPROGRAMS"
      !insertmacro RENOMEAR_ATALHO "$DESKTOP"
    ${ElseIf} ${FileExists} "$R1\uninstall.exe"
      ; a pessoa escolheu outra pasta: o app antigo sai, e os dados ficam
      ExecWait '$R0 /S _?=$R1'
      Delete "$R1\uninstall.exe"
      RMDir "$R1"
    ${EndIf}
    DeleteRegKey HKCU "${CHAVE_ANTIGA}"
    DeleteRegKey HKCU "${MANUKEY}\${NOME_ANTIGO}"
  ${EndIf}
!macroend
