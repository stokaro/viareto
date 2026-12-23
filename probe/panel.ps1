# The panel for a file with the folder of all apps in it.
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Threading;
[ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IShellItem { void BindToHandler(IntPtr a, ref Guid b, ref Guid c, out IntPtr d); void GetParent(out IShellItem p); void GetDisplayName(uint sigdn, [MarshalAs(UnmanagedType.LPWStr)] out string name); void GetAttributes(uint mask, out uint a); void Compare(IShellItem o, uint h, out int r); }
[ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IFileDialog {
  [PreserveSig] int Show(IntPtr owner); void SetFileTypes(uint n, [MarshalAs(UnmanagedType.LPArray)] Spec[] s); void SetFileTypeIndex(uint i); void GetFileTypeIndex(out uint i); void Advise(IntPtr e, out uint c); void Unadvise(uint c);
  void SetOptions(uint o); void GetOptions(out uint o); void SetDefaultFolder(IShellItem f); void SetFolder(IShellItem f); void GetFolder(out IShellItem f); void GetCurrentSelection(out IShellItem f); void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string n); void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string n);
  void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string t); void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string t); void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string t); void GetResult(out IShellItem i); void AddPlace(IShellItem i, uint fdap); void SetDefaultExtension([MarshalAs(UnmanagedType.LPWStr)] string t); void Close(int hr); }
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Spec { [MarshalAs(UnmanagedType.LPWStr)] public string name; [MarshalAs(UnmanagedType.LPWStr)] public string spec; }
[ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")] public class OpenDialog { }
public static class Panel {
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)] static extern void SHCreateItemFromParsingName(string n, IntPtr b, ref Guid r, out IShellItem i);
  public static string Answer = "";
  public static void Show(string folder, uint options, bool filter, string title) { Answer = "";
    var t = new Thread(() => { try { var d = (IFileDialog)new OpenDialog(); uint o; d.GetOptions(out o); d.SetOptions((o & ~0x40u) | options); d.SetTitle(title);
      if (filter) d.SetFileTypes(1, new[] { new Spec { name = "Apps", spec = "*.exe;*.lnk" } });
      var g = new Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"); IShellItem f; SHCreateItemFromParsingName(folder, IntPtr.Zero, ref g, out f); d.SetFolder(f);
      int hr = d.Show(IntPtr.Zero); if (hr != 0) { Answer = "ended with " + hr.ToString("x"); return; }
      IShellItem i; d.GetResult(out i); foreach (uint s in new uint[] { 0, 0x80028000, 0x80058000 }) { try { string n; i.GetDisplayName(s, out n); Answer += "[" + n + "] "; } catch (Exception e) { Answer += "[" + e.Message + "] "; } }
    } catch (Exception e) { Answer = e.ToString(); } }); t.SetApartmentState(ApartmentState.STA); t.Start(); }
}
'@
New-Item pics -ItemType Directory -Force | Out-Null
function Shot($name) { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\pics\$name.png") }
Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker -ErrorAction SilentlyContinue | Stop-Process -Force
"== rights"
# 0x80 all items that are not files, 0x1000 the file must exist, 0x100000 a shortcut stays one.
$user = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
foreach ($case in @("all", "shell:AppsFolder", 0x80, $false), @("all-filter", "shell:AppsFolder", 0x80, $true), @("all-exist", "shell:AppsFolder", 0x1080, $true), @("menu", $user, 0x101040, $true)) {
  "== $($case[0])"; [Panel]::Show($case[1], $case[2], $case[3], "Choose an App"); Start-Sleep 6; Shot $case[0]
  [Windows.Forms.SendKeys]::SendWait("+{TAB}"); Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait("chrome"); Start-Sleep 2; Shot "$($case[0])-typed"
  [Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 3; Shot "$($case[0])-after"; "  answer: $([Panel]::Answer)"
  if (-not [Panel]::Answer) { [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 2; "  then: $([Panel]::Answer)"; [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1 } }
exit 0
