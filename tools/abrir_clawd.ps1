<#
Abre o clawd.exe compilado, confere se ele continua de pé e fecha. Roda no CI a cada build (Windows,
PowerShell 7), e dá para rodar no seu PC com o Clawd fechado:

    pwsh tools/abrir_clawd.ps1 -Exe target/release/clawd.exe -Saida C:\temp\clawd

O Clawd usa uma pasta de dados nova, dentro de -Saida: não toca na sua configuração. O resultado sai no
log e em GITHUB_OUTPUT:

    veredito=ok            abriu, criou a janela e não gravou registro de erro
    veredito=quebrou       o erro é do Clawd: caiu, gravou registro de erro ou não criou a janela
    veredito=inconclusivo  não deu para saber, por causa da máquina (sem área de trabalho, por exemplo)

Só "quebrou" é culpa do app. Um erro neste script não escreve veredito nenhum.
#>
#Requires -Version 7
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Saida,
    # menos que os 20 s em que ele procura atualização: o teste não depende da internet
    [int] $Segundos = 12
)
$ErrorActionPreference = 'Stop'
# os acentos do log (sem console, fica como está)
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

function Dar-Veredito([string] $veredito, [string] $porque) {
    Write-Host ''
    Write-Host "Veredito: $veredito. $porque"
    if ($env:GITHUB_OUTPUT) {
        Add-Content -Path $env:GITHUB_OUTPUT -Value "veredito=$veredito"
        Add-Content -Path $env:GITHUB_OUTPUT -Value "porque=$porque"
    }
}

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Janelas {
    delegate bool Cada(IntPtr hwnd, IntPtr lp);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }
    [DllImport("user32.dll")] static extern bool EnumWindows(Cada f, IntPtr lp);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder s, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder s, int max);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Rect r);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr CreateWindowExW(uint ex, string cls, string title, uint style, int x, int y, int w, int h, IntPtr a, IntPtr b, IntPtr c, IntPtr d);
    [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr hwnd);

    /// As janelas de um processo: "classe | título | visível | posição".
    public static string[] De(int processo) {
        var todas = new List<string>();
        EnumWindows((hwnd, lp) => {
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            if (pid == (uint)processo) {
                var c = new StringBuilder(128); var t = new StringBuilder(256); Rect r;
                GetClassNameW(hwnd, c, c.Capacity); GetWindowTextW(hwnd, t, t.Capacity); GetWindowRect(hwnd, out r);
                todas.Add(c + " | " + t + " | " + (IsWindowVisible(hwnd) ? "visível" : "escondida") + " | " + r.L + "," + r.T + " a " + r.R + "," + r.B);
            }
            return true;
        }, IntPtr.Zero);
        return todas.ToArray();
    }

    /// Dá para criar aqui uma janela do mesmo tipo da do Clawd (em camadas, sempre por cima)?
    public static bool DaParaCriar() {
        IntPtr hwnd = CreateWindowExW(0x080800A8, "Static", "teste", 0x80000000, 0, 0, 1, 1, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        return hwnd != IntPtr.Zero && DestroyWindow(hwnd);
    }
}
'@

$Exe = (Resolve-Path $Exe).Path
$dados = Join-Path $Saida 'dados'
$registro = Join-Path $dados 'Clawd\erro.txt'
if (Test-Path $dados) { Remove-Item $dados -Recurse -Force }
$dados = (New-Item -ItemType Directory -Force $dados).FullName

$mutex = $null
if ([System.Threading.Mutex]::TryOpenExisting('Local\ClawdDesktopApp', [ref] $mutex)) {
    $mutex.Dispose()
    Dar-Veredito 'inconclusivo' 'Já tem um Clawd aberto nesta máquina: feche antes de testar.'
    return
}
$temTela = [Janelas]::DaParaCriar()
Write-Host "Área de trabalho: $(if ($temTela) { 'sim' } else { 'NÃO (nem este script consegue criar uma janela)' })"

$info = [System.Diagnostics.ProcessStartInfo]::new($Exe)
$info.UseShellExecute = $false
$info.WorkingDirectory = $dados
$info.Environment['LOCALAPPDATA'] = $dados
[void] $info.Environment.Remove('CLAWD_DIR')
$clawd = [System.Diagnostics.Process]::Start($info)
$janelas = @()
$caiu = $false
try {
    Write-Host "Aberto: $Exe (processo $($clawd.Id)). Esperando $Segundos s."
    $caiu = $clawd.WaitForExit($Segundos * 1000)
    if (-not $caiu) { $janelas = @([Janelas]::De($clawd.Id)) }

    # a foto é só para olhar depois: sem ela o teste vale do mesmo jeito
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $foto = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
        $tela = [System.Drawing.Graphics]::FromImage($foto)
        $tela.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
        $foto.Save((Join-Path $Saida 'tela.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        $tela.Dispose()
        $foto.Dispose()
    } catch {
        Write-Host "Sem foto da tela: $($_.Exception.Message)"
    }
} finally {
    # fecha só o processo que abriu aqui
    if (-not $clawd.HasExited) {
        $clawd.Kill()
        [void] $clawd.WaitForExit(5000)
    }
}

Write-Host "Janelas do Clawd ($($janelas.Count)):"
$janelas | ForEach-Object { Write-Host "  $_" }
$criou = @($janelas | Where-Object { $_.StartsWith('ClawdDesktop | ') }).Count -gt 0
$avisos = @($janelas | Where-Object { $_.StartsWith('#32770 | ') }).Count

if (Test-Path $registro) {
    Write-Host 'Registro de erro que ele deixou:'
    Get-Content $registro | ForEach-Object { Write-Host "  $_" }
    Copy-Item $registro (Join-Path $Saida 'erro.txt')
    Dar-Veredito 'quebrou' 'O Clawd gravou um registro de erro.'
} elseif ($caiu -and $clawd.ExitCode -ne 0) {
    Dar-Veredito 'quebrou' ('O Clawd fechou sozinho com o código 0x{0:X8}, sem deixar registro.' -f $clawd.ExitCode)
} elseif ($criou -and $avisos -eq 0) {
    Dar-Veredito 'ok' "Ficou aberto por $Segundos s, com a janela dele e sem registro de erro."
} elseif (-not $temTela) {
    Dar-Veredito 'inconclusivo' 'Esta máquina não deixa criar janela: não dá para testar o Clawd aqui.'
} elseif ($caiu) {
    Dar-Veredito 'quebrou' 'O Clawd abriu e fechou sozinho, sem erro.'
} elseif ($avisos -gt 0) {
    Dar-Veredito 'quebrou' 'O Clawd parou numa caixa de aviso ao abrir.'
} else {
    Dar-Veredito 'quebrou' 'O Clawd está aberto, mas não criou a janela dele.'
}
