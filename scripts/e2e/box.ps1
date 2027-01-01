# A normal Windows text box. Its text is also its window title, so the test can read it.
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object Windows.Forms.Form -Property @{ Width = 600; Height = 200; TopMost = $true }
$box = New-Object Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = 'Fill' }
$form.Controls.Add($box)
$box.Add_TextChanged({ $form.Text = "CRYSTEST|" + $box.Text })
$box.Text = [IO.File]::ReadAllText("$PSScriptRoot\box.txt", [Text.Encoding]::UTF8)
$form.Add_Shown({ $form.Activate(); [void]$box.Focus() })
# Never stays behind if the test is stopped
$timer = New-Object Windows.Forms.Timer -Property @{ Interval = 170000 }
$timer.Add_Tick({ $form.Close() })
$timer.Start()
[void]$form.ShowDialog()
