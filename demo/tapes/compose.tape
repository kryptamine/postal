# Compose in Neovim, whole: the recipient completes from the people the
# Accounts have mail from, a file from the disk, the body is Markdown, and
# :PostalSend sends it, with `u` in the hint line to take it back.
Output landing/public/media/compose.mp4
Output landing/public/media/compose.webm
Set FontSize 26
Set Width 1600
Set Height 1000
Source demo/tapes/setup.tape

Type "g"
Sleep 300ms
Show
Sleep 500ms
Type "c"
Sleep 1.2s
Type "jA"
Set TypingSpeed 260ms
Type "Ma"
Sleep 1.2s
Ctrl+N
Sleep 700ms
Ctrl+Y
Sleep 500ms
Escape
Set TypingSpeed 40ms
Type "jjASlides for the demo"
Escape
Type "oAttach: Documents/se"
Sleep 900ms
Ctrl+N
Sleep 500ms
Ctrl+Y
Sleep 400ms
Escape
Type "Go"
Type "Slides attached. The demo shows:"
Enter
Enter
Type "- search **as you type**"
Enter
Type "- results offline"
Escape
Sleep 1.2s
Type ":PostalSend"
Sleep 400ms
Enter
Sleep 2.5s
