# Records, once a second, how smooth the desktop is and what AutoShade is doing,
# from before autoshade-gui starts until shortly after it exits. No admin needed.
#   -Csv        where the samples go
#   -WaitSec    give up if AutoShade has not appeared after this long
#   -MaxSec     stop this long after AutoShade appeared, even if it is still open
#   -TailSec    keep recording this long after AutoShade exits
#   -KeepHours  when above 0, ignore the three limits above and record for this
#               many hours, across however many times AutoShade is opened and closed
# The process asks Windows for a 1 ms timer, so jit_max_ms sits near 1-2 ms on a
# quiet machine (it sat near 16 ms in recordings made before that was added).
param(
    [Parameter(Mandatory = $true)][string]$Csv,
    [int]$WaitSec = 1800,
    [int]$MaxSec = 900,
    [int]$TailSec = 15,
    [double]$KeepHours = 0
)

$src = @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

public static class LagWatch
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    // D3DKMT_OPENADAPTERFROMHDC and D3DKMT_WAITFORVERTICALBLANKEVENT (d3dkmthk.h).
    [StructLayout(LayoutKind.Sequential)] struct OPENADAPTER { public IntPtr hDc; public uint hAdapter; public uint luidLow; public int luidHigh; public uint source; }
    [StructLayout(LayoutKind.Sequential)] struct WAITVBLANK { public uint hAdapter; public uint hDevice; public uint source; }

    [DllImport("dwmapi.dll")] static extern int DwmFlush();
    [DllImport("dwmapi.dll")] static extern int DwmGetCompositionTimingInfo(IntPtr hwnd, byte[] info);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint msg, IntPtr w, IntPtr l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateDCW(string driver, string device, string port, IntPtr devmode);
    [DllImport("gdi32.dll")] static extern int D3DKMTOpenAdapterFromHdc(ref OPENADAPTER a);
    [DllImport("gdi32.dll")] static extern int D3DKMTWaitForVerticalBlankEvent(ref WAITVBLANK w);
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);

    static readonly object gate = new object();
    static long flushCount, flushMax, jitMax, pingShellMax, pingAsMax, vblankCount, vblankMax, curMoves, curGapMax;
    static volatile bool stop;
    static IntPtr asHwnd = IntPtr.Zero;

    // One DwmFlush returns per desktop composition (one per screen refresh), so
    // the count per second is the rate the desktop is really being drawn at and
    // the longest gap is the longest visible hitch.
    static void FlushLoop()
    {
        long last = Stopwatch.GetTimestamp();
        while (!stop)
        {
            if (DwmFlush() != 0) Thread.Sleep(5);
            long now = Stopwatch.GetTimestamp();
            long gap = now - last; last = now;
            lock (gate) { flushCount++; if (gap > flushMax) flushMax = gap; }
        }
    }

    // The screen's own refreshes, counted at the display driver. On a
    // variable-refresh screen a window can pull the whole screen down to its own
    // frame rate; nothing is busy then, and only this count shows it.
    static void VblankLoop()
    {
        OPENADAPTER a = new OPENADAPTER();
        a.hDc = CreateDCW("DISPLAY", null, null, IntPtr.Zero);
        if (a.hDc == IntPtr.Zero || D3DKMTOpenAdapterFromHdc(ref a) != 0)
        {
            lock (gate) { vblankCount = -1; }
            return;
        }
        WAITVBLANK v = new WAITVBLANK(); v.hAdapter = a.hAdapter; v.source = a.source;
        long last = Stopwatch.GetTimestamp();
        while (!stop)
        {
            if (D3DKMTWaitForVerticalBlankEvent(ref v) != 0) { Thread.Sleep(5); continue; }
            long now = Stopwatch.GetTimestamp();
            long gap = now - last; last = now;
            lock (gate) { if (vblankCount >= 0) vblankCount++; if (gap > vblankMax) vblankMax = gap; }
        }
    }

    // How late a 1 ms sleep wakes: the scheduler's own stalls.
    static void JitterLoop()
    {
        long last = Stopwatch.GetTimestamp();
        while (!stop)
        {
            Thread.Sleep(1);
            long now = Stopwatch.GetTimestamp();
            long gap = now - last; last = now;
            lock (gate) { if (gap > jitMax) jitMax = gap; }
        }
    }

    // The pointer's position, read every millisecond: how many times it changed
    // and the longest wait between two changes inside one movement (waits of a
    // second or more count as the hand resting). A pointer that jumps instead of
    // gliding shows as few changes with long waits while the hand is moving.
    static void CursorLoop()
    {
        POINT prev; GetCursorPos(out prev);
        long lastChange = 0;
        while (!stop)
        {
            Thread.Sleep(1);
            POINT p; GetCursorPos(out p);
            if (p.X == prev.X && p.Y == prev.Y) continue;
            prev = p;
            long now = Stopwatch.GetTimestamp();
            long gap = lastChange == 0 ? 0 : now - lastChange; lastChange = now;
            lock (gate) { curMoves++; if (gap < Stopwatch.Frequency && gap > curGapMax) curGapMax = gap; }
        }
    }

    static long Ping(IntPtr h)
    {
        if (h == IntPtr.Zero) return -1;
        long t0 = Stopwatch.GetTimestamp();
        IntPtr res;
        SendMessageTimeoutW(h, 0, IntPtr.Zero, IntPtr.Zero, 0x0002, 5000, out res);
        return Stopwatch.GetTimestamp() - t0;
    }

    // How long the taskbar's and AutoShade's own window take to answer an empty
    // message: what "other windows feel slow" looks like in numbers.
    static void PingLoop()
    {
        while (!stop)
        {
            long a = Ping(FindWindowW("Shell_TrayWnd", null));
            long b = Ping(asHwnd);
            lock (gate) { if (a > pingShellMax) pingShellMax = a; if (b > pingAsMax) pingAsMax = b; }
            Thread.Sleep(200);
        }
    }

    static double Ms(long ticks) { return ticks < 0 ? -1 : Math.Round(ticks * 1000.0 / Stopwatch.Frequency, 1); }

    static Dictionary<string, long> ReadProcCpu()
    {
        Dictionary<string, long> d = new Dictionary<string, long>();
        InstanceDataCollectionCollection all = new PerformanceCounterCategory("Process").ReadCategory();
        foreach (InstanceData i in all["% Processor Time"].Values) d[i.InstanceName] = i.RawValue;
        return d;
    }

    static Dictionary<string, CounterSample> ReadSamples(string category, string counter)
    {
        Dictionary<string, CounterSample> d = new Dictionary<string, CounterSample>();
        InstanceDataCollectionCollection all = new PerformanceCounterCategory(category).ReadCategory();
        foreach (InstanceData i in all[counter].Values) d[i.InstanceName] = i.Sample;
        return d;
    }

    static readonly Dictionary<int, string> names = new Dictionary<int, string>();
    static string NameOf(int pid)
    {
        string n;
        if (names.TryGetValue(pid, out n)) return n;
        try { n = Process.GetProcessById(pid).ProcessName; }
        catch (Exception) { n = "pid" + pid; } // the process is gone or not ours to open: keep its number
        names[pid] = n;
        return n;
    }

    static string Top(Dictionary<string, double> d, int n, string fmt)
    {
        List<KeyValuePair<string, double>> l = new List<KeyValuePair<string, double>>(d);
        l.Sort(delegate(KeyValuePair<string, double> x, KeyValuePair<string, double> y) { return y.Value.CompareTo(x.Value); });
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < l.Count && i < n; i++)
        {
            if (l[i].Value <= 0) break;
            if (sb.Length > 0) sb.Append(' ');
            sb.Append(l[i].Key).Append('=').Append(l[i].Value.ToString(fmt));
        }
        return sb.ToString();
    }

    static void Add(Dictionary<string, double> d, string k, double v)
    {
        double o; d.TryGetValue(k, out o); d[k] = o + v;
    }

    public static void Run(string csv, int waitSec, int maxSec, int tailSec, double keepSec)
    {
        Regex gpuRe = new Regex(@"pid_(\d+)_luid_(0x[0-9A-Fa-f]+_0x[0-9A-Fa-f]+)_phys_\d+_eng_\d+_engtype_(\w+)");
        PerformanceCounter cpu = new PerformanceCounter("Processor Information", "% Processor Time", "_Total");
        PerformanceCounter dpc = new PerformanceCounter("Processor Information", "% DPC Time", "_Total");
        PerformanceCounter intr = new PerformanceCounter("Processor Information", "% Interrupt Time", "_Total");
        PerformanceCounter avail = new PerformanceCounter("Memory", "Available MBytes");
        PerformanceCounter pages = new PerformanceCounter("Memory", "Pages/sec");
        PerformanceCounter diskq = new PerformanceCounter("PhysicalDisk", "Avg. Disk Queue Length", "_Total");
        PerformanceCounter ctx = new PerformanceCounter("System", "Context Switches/sec");
        cpu.NextValue(); dpc.NextValue(); intr.NextValue(); pages.NextValue(); diskq.NextValue(); ctx.NextValue();

        timeBeginPeriod(1);
        foreach (ThreadStart ts in new ThreadStart[] { FlushLoop, VblankLoop, JitterLoop, CursorLoop, PingLoop })
        {
            Thread t = new Thread(ts); t.IsBackground = true; t.Start();
        }

        using (StreamWriter w = new StreamWriter(csv, false, new UTF8Encoding(false)))
        {
            w.AutoFlush = true;
            w.WriteLine("t_s,clock,as_up,as_cpu_cores,as_ws_mb,as_threads,as_state,as_fg,as_rect,fg_proc,"
                + "flush_per_s,flush_max_ms,vblank_per_s,vblank_max_ms,jit_max_ms,ping_shell_ms,ping_as_ms,"
                + "cur_moves,cur_gap_ms,cpu_pct,dpc_pct,intr_pct,avail_mb,"
                + "pages_s,diskq,ctxsw_s,refresh_hz,as_gpu_pct,as_gpu_luid,as_vram_mb,gpu_by_luid,vram_mb_by_luid,"
                + "shared_mb_by_luid,top_cpu_cores,top_gpu_pct");

            Stopwatch sw = Stopwatch.StartNew();
            Dictionary<string, long> procPrev = ReadProcCpu();
            Dictionary<string, CounterSample> gpuPrev = ReadSamples("GPU Engine", "Utilization Percentage");
            long tPrev = Stopwatch.GetTimestamp();
            TimeSpan asCpuPrev = TimeSpan.Zero; int asPidPrev = -1;
            double seenAt = -1, goneAt = -1;

            while (true)
            {
                Thread.Sleep(1000);
                double t = sw.Elapsed.TotalSeconds;
                long tNow = Stopwatch.GetTimestamp();
                double dt = (tNow - tPrev) / (double)Stopwatch.Frequency; tPrev = tNow;

                long fc, fm, vc, vm, jm, ps, pa, cm, cg;
                lock (gate)
                {
                    fc = flushCount; fm = flushMax; vc = vblankCount; vm = vblankMax; jm = jitMax;
                    ps = pingShellMax; pa = pingAsMax; cm = curMoves; cg = curGapMax;
                    flushCount = 0; flushMax = 0; vblankMax = 0; jitMax = 0; pingShellMax = 0; pingAsMax = -1;
                    curMoves = 0; curGapMax = 0;
                    if (vblankCount > 0) vblankCount = 0;
                }

                // AutoShade itself.
                bool up = false; double asCores = 0, asWs = 0; int asThreads = 0, asPid = -1;
                string state = "", rect = ""; bool asFg = false;
                Process[] ps2 = Process.GetProcessesByName("autoshade-gui");
                if (ps2.Length > 0)
                {
                    Process p = ps2[0];
                    try
                    {
                        up = true; asPid = p.Id;
                        TimeSpan c = p.TotalProcessorTime;
                        if (asPid == asPidPrev) asCores = (c - asCpuPrev).TotalSeconds / dt;
                        asCpuPrev = c; asPidPrev = asPid;
                        asWs = p.WorkingSet64 / 1048576.0; asThreads = p.Threads.Count;
                        IntPtr h = p.MainWindowHandle; asHwnd = h;
                        if (h != IntPtr.Zero)
                        {
                            state = IsIconic(h) ? "min" : (IsZoomed(h) ? "max" : "normal");
                            RECT r; GetWindowRect(h, out r);
                            rect = r.L + ":" + r.T + ":" + (r.R - r.L) + "x" + (r.B - r.T);
                            asFg = GetForegroundWindow() == h;
                        }
                    }
                    catch (Exception) { up = false; } // it exited between the listing and the read
                }
                if (!up) asHwnd = IntPtr.Zero;

                string fgName = "";
                uint fgPid; GetWindowThreadProcessId(GetForegroundWindow(), out fgPid);
                if (fgPid != 0) fgName = NameOf((int)fgPid);

                // Every process's CPU, in cores.
                Dictionary<string, double> cpuTop = new Dictionary<string, double>();
                try
                {
                    Dictionary<string, long> procNow = ReadProcCpu();
                    foreach (KeyValuePair<string, long> kv in procNow)
                    {
                        long old;
                        if (kv.Key == "_Total" || kv.Key == "Idle" || !procPrev.TryGetValue(kv.Key, out old)) continue;
                        cpuTop[kv.Key] = (kv.Value - old) / 1e7 / dt;
                    }
                    procPrev = procNow;
                }
                catch (Exception) { cpuTop.Clear(); } // a process list that changed mid-read: skip this second

                // GPU load per process and per adapter; video memory per adapter,
                // on the card (dedicated) and spilled into main memory (shared).
                Dictionary<string, double> gpuTop = new Dictionary<string, double>();
                Dictionary<string, double> gpuLuid = new Dictionary<string, double>();
                Dictionary<string, double> vramLuid = new Dictionary<string, double>();
                Dictionary<string, double> sharedLuid = new Dictionary<string, double>();
                double asGpu = 0, asVram = 0; string asLuid = "";
                try
                {
                    Dictionary<string, CounterSample> gpuNow = ReadSamples("GPU Engine", "Utilization Percentage");
                    foreach (KeyValuePair<string, CounterSample> kv in gpuNow)
                    {
                        CounterSample old;
                        if (!gpuPrev.TryGetValue(kv.Key, out old)) continue;
                        double v = CounterSample.Calculate(old, kv.Value);
                        if (v <= 0.05) continue;
                        Match m = gpuRe.Match(kv.Key);
                        if (!m.Success) continue;
                        int pid = int.Parse(m.Groups[1].Value);
                        Add(gpuTop, NameOf(pid) + ":" + m.Groups[3].Value, v);
                        Add(gpuLuid, m.Groups[2].Value, v);
                        if (pid == asPid) { asGpu += v; asLuid = m.Groups[2].Value; }
                    }
                    gpuPrev = gpuNow;
                    InstanceDataCollectionCollection mem = new PerformanceCounterCategory("GPU Adapter Memory").ReadCategory();
                    foreach (InstanceData i in mem["Dedicated Usage"].Values)
                        vramLuid[i.InstanceName.Replace("luid_", "").Replace("_phys_0", "")] = i.RawValue / 1048576.0;
                    foreach (InstanceData i in mem["Shared Usage"].Values)
                        sharedLuid[i.InstanceName.Replace("luid_", "").Replace("_phys_0", "")] = i.RawValue / 1048576.0;
                    if (up)
                        foreach (InstanceData i in new PerformanceCounterCategory("GPU Process Memory").ReadCategory()["Dedicated Usage"].Values)
                            if (i.InstanceName.StartsWith("pid_" + asPid + "_")) asVram += i.RawValue / 1048576.0;
                }
                catch (Exception) { gpuTop.Clear(); } // GPU counters missing for a second: leave the columns empty

                double hz = 0;
                byte[] ti = new byte[292];
                BitConverter.GetBytes((uint)292).CopyTo(ti, 0);
                if (DwmGetCompositionTimingInfo(IntPtr.Zero, ti) == 0)
                {
                    uint num = BitConverter.ToUInt32(ti, 4), den = BitConverter.ToUInt32(ti, 8);
                    if (den != 0) hz = Math.Round(num / (double)den, 1);
                }

                w.WriteLine(string.Join(",", new string[] {
                    t.ToString("0.0"), DateTime.Now.ToString("HH:mm:ss"), up ? "1" : "0",
                    asCores.ToString("0.00"), asWs.ToString("0"), asThreads.ToString(), state, asFg ? "1" : "0", rect, fgName,
                    (fc / dt).ToString("0"), Ms(fm).ToString(), vc < 0 ? "-1" : (vc / dt).ToString("0"), Ms(vm).ToString(),
                    Ms(jm).ToString(), Ms(ps).ToString(), Ms(pa).ToString(), cm.ToString(), Ms(cg).ToString(),
                    cpu.NextValue().ToString("0.0"), dpc.NextValue().ToString("0.00"), intr.NextValue().ToString("0.00"),
                    avail.NextValue().ToString("0"), pages.NextValue().ToString("0"), diskq.NextValue().ToString("0.00"),
                    ctx.NextValue().ToString("0"), hz.ToString(), asGpu.ToString("0.0"), asLuid, asVram.ToString("0"),
                    "\"" + Top(gpuLuid, 4, "0.0") + "\"", "\"" + Top(vramLuid, 4, "0") + "\"",
                    "\"" + Top(sharedLuid, 4, "0") + "\"",
                    "\"" + Top(cpuTop, 6, "0.00") + "\"", "\"" + Top(gpuTop, 6, "0.0") + "\"" }));

                if (keepSec > 0)
                {
                    if (t > keepSec) { w.WriteLine("# end: keep-hours limit"); break; }
                    continue;
                }
                if (up) { if (seenAt < 0) seenAt = t; goneAt = -1; }
                else if (seenAt >= 0 && goneAt < 0) goneAt = t;
                if (seenAt < 0 && t > waitSec) { w.WriteLine("# end: AutoShade never appeared"); break; }
                if (seenAt >= 0 && t - seenAt > maxSec) { w.WriteLine("# end: time limit"); break; }
                if (goneAt >= 0 && t - goneAt > tailSec) { w.WriteLine("# end: AutoShade exited"); break; }
            }
        }
        stop = true;
    }
}
'@

Add-Type -TypeDefinition $src
[LagWatch]::Run($Csv, $WaitSec, $MaxSec, $TailSec, $KeepHours * 3600)
