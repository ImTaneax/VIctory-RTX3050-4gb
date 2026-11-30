# Names offsets in victory.exe (as VICTORY_SAMPLE logs them) with the release build's PDB, through
# the system's dbghelp.dll: bench\symbolize.ps1 0x5b9f40 0x90f30 ...  (offsets from the image base;
# the exe and PDB must be the build that ran).
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Offsets)
$exe = 'C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg\target\release\victory.exe'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Sym {
    [DllImport("dbghelp.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SymInitializeW(IntPtr process, string searchPath, bool invade);
    [DllImport("dbghelp.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern ulong SymLoadModuleExW(IntPtr process, IntPtr file, string image, string module, ulong baseOfDll, uint dllSize, IntPtr data, uint flags);
    [DllImport("dbghelp.dll", SetLastError = true)]
    public static extern uint SymSetOptions(uint options);
    [DllImport("dbghelp.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SymFromAddrW(IntPtr process, ulong address, out ulong displacement, IntPtr symbol);
    public static string Name(IntPtr process, ulong address) {
        const int max = 1024;
        IntPtr buf = Marshal.AllocHGlobal(88 + max * 2);
        try {
            for (int i = 0; i < 88 + max * 2; i++) Marshal.WriteByte(buf, i, 0);
            Marshal.WriteInt32(buf, 0, 88);          // SizeOfStruct (SYMBOL_INFOW)
            Marshal.WriteInt32(buf, 80, max);        // MaxNameLen
            ulong disp;
            if (!SymFromAddrW(process, address, out disp, buf)) return "?";
            int len = Marshal.ReadInt32(buf, 76);    // NameLen
            string name = Marshal.PtrToStringUni(new IntPtr(buf.ToInt64() + 84), len);
            return name + "+0x" + disp.ToString("x");
        } finally { Marshal.FreeHGlobal(buf); }
    }
}
'@
$h = [IntPtr]12345
[Sym]::SymSetOptions(0x2 -bor 0x10) | Out-Null   # UNDNAME | LOAD_LINES
[Sym]::SymInitializeW($h, (Split-Path $exe), $false) | Out-Null
$base = 0x140000000
[Sym]::SymLoadModuleExW($h, [IntPtr]::Zero, $exe, $null, $base, 0, [IntPtr]::Zero, 0) | Out-Null
foreach ($o in $Offsets) {
    $off = [Convert]::ToUInt64($o.Replace('0x', ''), 16)
    '{0,-10} {1}' -f $o, [Sym]::Name($h, $base + $off)
}
