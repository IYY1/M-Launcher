; خطوات إضافية لمثبّت M Launcher (Tauri ينادي NSIS_HOOK_PREINSTALL قبل ما يقفل البرنامج القديم).
;
; لو البرنامج قاعد يقيس لعبة (PresentMon.exe اللي جنبه شغال)، ننتظر لين تخلص اللعبة، عشان التثبيت
; ما يقطع القياس. التثبيت الصامت (/S) ينتظر لحاله، لين 4 ساعات بالكثير. التثبيت العادي يسألك.

!macro NSIS_HOOK_PREINSTALL
  StrCpy $R8 0 ; سألناه؟
  StrCpy $R6 0 ; كم مرة انتظرنا (كل مرة 10 ثواني)
  mesh_wait_loop:
    StrCpy $R7 0 ; القياس شغال؟
    !insertmacro RestartManager_StartSession $R0
    ${If} $R0 != ""
      !insertmacro RestartManager_RegisterFile $R0 "$INSTDIR\PresentMon.exe"
      ${If} $0 != 0
        ; النسخ الجديدة: PresentMon يتحمّل لمجلد البيانات لما تفعّل القياس
        !insertmacro RestartManager_RegisterFile $R0 "$APPDATA\M-Launcher\tools\PresentMon.exe"
      ${EndIf}
      ${If} $0 = 0
        System::Call 'RSTRTMGR::RmGetList(p R0, *i .r1, *i .r2, p 0, *i .r3) i .r0'
        ${If} $0 = ${ERROR_MORE_DATA}
          StrCpy $R7 1
        ${EndIf}
      ${EndIf}
      !insertmacro RestartManager_EndSession $R0
    ${EndIf}
    StrCmp $R7 1 0 mesh_done
    IntCmp $R6 1440 mesh_done 0 mesh_done
    IfSilent mesh_sleep 0
    StrCmp $R8 1 mesh_sleep 0
    StrCpy $R8 1
    MessageBox MB_OKCANCEL|MB_ICONINFORMATION "M Launcher is measuring a game right now.$\r$\nThe installer will wait until you close the game, so the measurement isn't lost.$\r$\n$\r$\nالبرنامج قاعد يقيس لعبة الحين. التثبيت بينتظر لين تقفل اللعبة عشان القياس ما ينقطع.$\r$\n$\r$\nOK = wait / انتظر     Cancel = install now / ثبّت الحين" IDOK mesh_sleep IDCANCEL mesh_done
    mesh_sleep:
      IntOp $R6 $R6 + 1
      Sleep 10000
      Goto mesh_wait_loop
  mesh_done:
  ; MESH Ranks (mesh-ranks\MeshRanks.exe) runs as administrator, so a running copy can't be closed or
  ; overwritten from here. Windows still lets a running exe be renamed: move it aside, so the new one
  ; can be copied in. The old file is removed the next time this runs.
  Delete "$INSTDIR\mesh-ranks\MeshRanks.old.exe"
  IfFileExists "$INSTDIR\mesh-ranks\MeshRanks.exe" 0 +3
    Delete "$INSTDIR\mesh-ranks\MeshRanks.exe"
    Rename "$INSTDIR\mesh-ranks\MeshRanks.exe" "$INSTDIR\mesh-ranks\MeshRanks.old.exe"
!macroend

; الحذف: لو اخترت «احذف بيانات البرنامج» في الحذف، نمسح بعد مجلد بياناتنا (M-Launcher) والمفاتيح
; المحفوظة في خزنة ويندوز (بما فيها Epic). بدون الاختيار تظل (لو رجعت ثبّته تلقى كل شي مثل ما كان).
; (Tauri يمسح بروحه مجلدات com.m.launcher ومدخل التشغيل مع ويندوز.)
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\M-Launcher"
    nsExec::Exec 'cmdkey /delete:igdb.M-Launcher'
    nsExec::Exec 'cmdkey /delete:steam-api.M-Launcher'
    nsExec::Exec 'cmdkey /delete:epic.M-Launcher'
    nsExec::Exec 'cmdkey /delete:itad.M-Launcher'
  ${EndIf}
!macroend
