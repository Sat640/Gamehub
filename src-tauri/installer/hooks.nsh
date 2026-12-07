; GameHub: Aussehen und Texte des Installers.
; Diese Datei bindet Tauri vor dem Aufbau der Installer-Seiten ein.

; Dunkles Design passend zur App
!define MUI_BGCOLOR "111214"
!define MUI_TEXTCOLOR "F2F3F5"
!define MUI_HEADERIMAGE_RIGHT
!define MUI_INSTFILESPAGE_COLORS "E4E5E7 111214"
!define MUI_INSTFILESPAGE_PROGRESSBAR "smooth"
!define MUI_ABORTWARNING

; Eigene Texte
!define MUI_WELCOMEPAGE_TITLE "Willkommen bei GameHub"
!define MUI_WELCOMEPAGE_TEXT "Spiele, Musik, Discord und Clips – alles an einem Ort.$\r$\n$\r$\nDie Installation dauert nur einen Moment und braucht keine Administratorrechte.$\r$\n$\r$\nKlicke auf „Weiter“, um fortzufahren."
!define MUI_FINISHPAGE_TITLE "GameHub ist bereit"
!define MUI_FINISHPAGE_TEXT "Die Installation ist abgeschlossen.$\r$\n$\r$\nTipp: Mit Alt+G öffnest du das Overlay im Spiel, mit Alt+F10 speicherst du einen Clip."
