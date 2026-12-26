// What an app costs, with all its helper processes: measure <pid> <seconds>. Prints one line of JSON.
// Everything is read, nothing is changed, and no extra rights are needed.
import CoreGraphics
import Foundation
import IOKit

let root = pid_t(CommandLine.arguments[1])!, seconds = Double(CommandLine.arguments[2])!
typealias Responsible = @convention(c) (pid_t) -> pid_t
let responsible = unsafeBitCast(dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_get_pid_responsible_for_pid"), to: Responsible.self)
var base = mach_timebase_info_data_t()
mach_timebase_info(&base)
let tick = Double(base.numer) / Double(base.denom) / 1e9

func name(_ pid: pid_t) -> String {
    var room = [CChar](repeating: 0, count: 256)
    proc_name(pid, &room, 256)
    return String(cString: room)
}
func family() -> [pid_t] {
    var pids = [pid_t](repeating: 0, count: 8192)
    let count = proc_listallpids(&pids, Int32(pids.count * 4))
    return pids.prefix(Int(count)).filter { $0 > 0 && ($0 == root || responsible($0) == root) }
}

struct Cost { var cpu = 0.0, energy = 0.0, wakes = 0.0, gpu = 0.0, memory = 0.0, cycles = 0.0 }
func usage(_ pid: pid_t) -> Cost {
    var info = rusage_info_v6()
    let got = withUnsafeMutablePointer(to: &info) { $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(pid, RUSAGE_INFO_V6, $0) } }
    guard got == 0 else { return Cost() }
    return Cost(cpu: Double(info.ri_user_time + info.ri_system_time) * tick, energy: Double(info.ri_energy_nj) / 1e9, wakes: Double(info.ri_pkg_idle_wkups + info.ri_interrupt_wkups), memory: Double(info.ri_phys_footprint) / 1_048_576, cycles: Double(info.ri_cycles))
}
/// Seconds of the graphics chip, by process.
func chip() -> [pid_t: Double] {
    var all: [pid_t: Double] = [:], every: io_iterator_t = 0
    // The clients hang under the chip and are not registered themselves.
    guard IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching("AGXAccelerator"), &every) == KERN_SUCCESS else { return all }
    while case let one = IOIteratorNext(every), one != 0 {
        var children: io_iterator_t = 0
        IORegistryEntryGetChildIterator(one, kIOServicePlane, &children)
        while case let child = IOIteratorNext(children), child != 0 {
            let made = IORegistryEntryCreateCFProperty(child, "IOUserClientCreator" as CFString, nil, 0)?.takeRetainedValue() as? String ?? ""
            let used = IORegistryEntryCreateCFProperty(child, "AppUsage" as CFString, nil, 0)?.takeRetainedValue() as? [[String: Any]] ?? []
            if let pid = pid_t(made.dropFirst(4).prefix { $0 != "," }) { all[pid, default: 0] += used.reduce(0) { $0 + ((($1["accumulatedGPUTime"] as? NSNumber)?.doubleValue ?? 0) / 1e9) } }
            IOObjectRelease(child)
        }
        IOObjectRelease(children)
        IOObjectRelease(one)
    }
    IOObjectRelease(every)
    return all
}
func run(_ tool: String, _ words: [String]) -> String {
    let task = Process(), out = Pipe()
    (task.executableURL, task.arguments, task.standardOutput) = (URL(filePath: tool), words, out)
    try? task.run()
    let said = out.fileHandleForReading.readDataToEndOfFile()
    task.waitUntilExit()
    return String(decoding: said, as: UTF8.self)
}
let drawer = pid_t(run("/usr/bin/pgrep", ["-x", "WindowServer"]).trimmingCharacters(in: .whitespacesAndNewlines))!
func drawerTime() -> Double {
    run("/bin/ps", ["-o", "time=", "-p", "\(drawer)"]).trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ":").reduce(0) { $0 * 60 + (Double($1) ?? 0) }
}
/// The whole Mac's draw as its own meter adds it up, and how many times it did.
func meter() -> (Double, Double) {
    let battery = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("AppleSmartBattery"))
    defer { IOObjectRelease(battery) }
    let told = IORegistryEntryCreateCFProperty(battery, "PowerTelemetryData" as CFString, nil, 0)?.takeRetainedValue() as? [String: NSNumber] ?? [:]
    return (told["AccumulatedSystemLoad"]?.doubleValue ?? 0, told["SystemLoadAccumulatorCount"]?.doubleValue ?? 0)
}

/// The app's windows on the screen, and how much of each no window in front of it covers. Only places are read, not pictures.
func windows() -> [String] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    var front: [CGRect] = [], said: [String] = []
    for window in all {
        guard let words = window["kCGWindowBounds"] as? NSDictionary, let box = CGRect(dictionaryRepresentation: words), (window["kCGWindowAlpha"] as? Double ?? 0) == 1 else { continue }
        if window["kCGWindowOwnerPID"] as? pid_t == root {
            var seen = 0, points = 0
            for x in stride(from: box.minX + 2, to: box.maxX, by: 8) { for y in stride(from: box.minY + 2, to: box.maxY, by: 8) {
                points += 1
                if !front.contains(where: { $0.contains(CGPoint(x: x, y: y)) }) { seen += 1 }
            } }
            said.append("level \(window["kCGWindowLayer"] ?? "") at \(Int(box.minX)),\(Int(box.minY)) \(Int(box.width))x\(Int(box.height)) seen \(points == 0 ? 0 : seen * 100 / points)%")
        }
        front.append(box)
    }
    return said
}

let pids = family(), before = pids.map(usage), chips = chip(), drawn = drawerTime(), load = meter(), began = Date.now
var most = 0.0
while Date.now.timeIntervalSince(began) < seconds {
    Thread.sleep(forTimeInterval: min(1, seconds))
    most = max(most, pids.reduce(0) { $0 + usage($1).memory })
}
let time = Date.now.timeIntervalSince(began), after = pids.map(usage), chipsNow = chip(), loadNow = meter(), drawnNow = drawerTime()
func sum(_ what: KeyPath<Cost, Double>) -> Double { zip(before, after).reduce(0) { $0 + $1.1[keyPath: what] - $1.0[keyPath: what] } / time }
func round_(_ number: Double) -> Double { (number * 1000).rounded() / 1000 }
let told: [String: Any] = [
    "seconds": round_(time), "windows": windows(), "each_mb": zip(pids, after).map { "\(name($0)) \(Int($1.memory))" },
    "cpu_percent": round_(sum(\.cpu) * 100), "energy_mw": round_(sum(\.energy) * 1000), "wakes_a_second": round_(sum(\.wakes)),
    "gpu_percent": round_(pids.reduce(0) { $0 + (chipsNow[$1] ?? 0) - (chips[$1] ?? 0) } / time * 100),
    "memory_mb": round_(after.reduce(0) { $0 + $1.memory }), "memory_most_mb": round_(most),
    "drawer_cpu_percent": round_((drawnNow - drawn) / time * 100), "drawer_gpu_percent": round_(((chipsNow[drawer] ?? 0) - (chips[drawer] ?? 0)) / time * 100),
    "mac_mw": loadNow.1 > load.1 ? round_((loadNow.0 - load.0) / (loadNow.1 - load.1)) : -1, "each_cpu": zip(pids, zip(before, after)).map { "\(name($0)) \(round_(($1.1.cpu - $1.0.cpu) / time * 100))" },
]
print(String(decoding: try! JSONSerialization.data(withJSONObject: told, options: [.sortedKeys]), as: UTF8.self))
