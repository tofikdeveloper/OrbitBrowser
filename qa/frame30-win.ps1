# Sends window messages to Orbit's native frame for qa/frame30.cjs.
# It never moves the real mouse or touches the clipboard.
param([string]$Op, [long]$Hwnd, [int]$X = 0, [int]$Y = 0, [string]$Text = '')
Add-Type -Namespace Q30 -Name W -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessageW(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageW(System.IntPtr h, uint m, System.IntPtr w, string l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageW(System.IntPtr h, uint m, System.IntPtr w, System.Text.StringBuilder l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
'@
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$h = [IntPtr]$Hwnd
$pos = [IntPtr](($Y -shl 16) -bor ($X -band 0xffff))
switch ($Op) {
  'click' {
    [void][Q30.W]::PostMessageW($h, 0x200, [IntPtr]0, $pos)   # WM_MOUSEMOVE
    [void][Q30.W]::PostMessageW($h, 0x201, [IntPtr]1, $pos)   # WM_LBUTTONDOWN
    [void][Q30.W]::PostMessageW($h, 0x202, [IntPtr]0, $pos)   # WM_LBUTTONUP
  }
  'rclick' {
    [void][Q30.W]::PostMessageW($h, 0x200, [IntPtr]0, $pos)   # WM_MOUSEMOVE
    [void][Q30.W]::PostMessageW($h, 0x205, [IntPtr]0, $pos)   # WM_RBUTTONUP
  }
  'up' {
    [void][Q30.W]::PostMessageW($h, 0x200, [IntPtr]0, $pos)   # WM_MOUSEMOVE
    [void][Q30.W]::PostMessageW($h, 0x202, [IntPtr]0, $pos)   # WM_LBUTTONUP
  }
  'down' {
    [void][Q30.W]::PostMessageW($h, 0x200, [IntPtr]0, $pos)   # WM_MOUSEMOVE
    [void][Q30.W]::PostMessageW($h, 0x201, [IntPtr]1, $pos)   # WM_LBUTTONDOWN
  }
  'drag' { [void][Q30.W]::PostMessageW($h, 0x200, [IntPtr]1, $pos) } # WM_MOUSEMOVE with the left button held
  'key' { [void][Q30.W]::PostMessageW($h, 0x100, [IntPtr]$X, [IntPtr]0) } # WM_KEYDOWN
  'move' { [void][Q30.W]::PostMessageW($h, 0x200, [IntPtr]0, $pos) } # WM_MOUSEMOVE
  'leave' { [void][Q30.W]::PostMessageW($h, 0x2A3, [IntPtr]0, [IntPtr]0) } # WM_MOUSELEAVE
  'type' { [void][Q30.W]::SendMessageW($h, 0x000C, [IntPtr]0, $Text) } # WM_SETTEXT
  'enter' {
    [void][Q30.W]::SendMessageW($h, 0x000C, [IntPtr]0, $Text) # WM_SETTEXT
    [void][Q30.W]::PostMessageW($h, 0x100, [IntPtr]13, [IntPtr]0) # WM_KEYDOWN VK_RETURN
  }
  'text' {
    $sb = New-Object System.Text.StringBuilder 2048
    [void][Q30.W]::SendMessageW($h, 0x000D, [IntPtr]2048, $sb) # WM_GETTEXT
    $sb.ToString()
  }
  'visible' { [Q30.W]::IsWindowVisible($h) }
}
