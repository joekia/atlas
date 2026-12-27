// Says whether the Mac's sound output is at rest: 0 when nothing plays, 1 when something does. With a word after it, prints the
// output's name and rate, and who uses it. The simulator's own system services do not count: they hold the output open for
// hours without a sound. An app in the simulator does.
import CoreAudio
import Foundation

func read<Value>(_ object: AudioObjectID, _ what: AudioObjectPropertySelector, _ start: Value) -> Value {
    var place = AudioObjectPropertyAddress(mSelector: what, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain), value = start, size = UInt32(MemoryLayout<Value>.size)
    AudioObjectGetPropertyData(object, &place, 0, nil, &size, &value)
    return value
}
let system = AudioObjectID(kAudioObjectSystemObject)
let device = read(system, kAudioHardwarePropertyDefaultOutputDevice, AudioObjectID(0))
let name = read(device, kAudioObjectPropertyName, "" as CFString), rate = read(device, kAudioDevicePropertyNominalSampleRate, 0.0), runs = read(device, kAudioDevicePropertyDeviceIsRunningSomewhere, UInt32(0))

/// Every program that sends something to an output now, by where it lies.
func senders() -> [String]? {
    var place = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyProcessObjectList, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain), size = UInt32(0)
    guard AudioObjectGetPropertyDataSize(system, &place, 0, nil, &size) == noErr else { return nil }
    var all = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
    guard AudioObjectGetPropertyData(system, &place, 0, nil, &size, &all) == noErr else { return nil }
    return all.filter { read($0, kAudioProcessPropertyIsRunningOutput, UInt32(0)) != 0 }.map { one in
        let pid = read(one, kAudioProcessPropertyPID, pid_t(0))
        var path = [CChar](repeating: 0, count: 4096)
        return proc_pidpath(pid, &path, 4096) > 0 ? String(cString: path) : "program \(pid)"
    }
}
let who = runs == 0 ? [] : senders(), others = who?.filter { !$0.contains("/CoreSimulator/Profiles/Runtimes/") }
// It runs and nobody is named: then somebody plays, as far as can be known.
let rests = runs == 0 || (who?.isEmpty == false && others?.isEmpty == true)
if CommandLine.arguments.count > 1 {
    print("\(name) \(Int(rate)) Hz, \(runs == 0 ? "at rest" : rests ? "held by the simulator only" : "playing")")
    for one in who ?? [] { print("  \(one)") }
}
exit(rests ? 0 : 1)
