// Says whether the Mac's sound output is at rest: 0 when nothing plays, 1 when something does. Prints the output's name and rate.
import CoreAudio
import Foundation

func read<Value>(_ object: AudioObjectID, _ what: AudioObjectPropertySelector, _ start: Value) -> Value {
    var place = AudioObjectPropertyAddress(mSelector: what, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain), value = start, size = UInt32(MemoryLayout<Value>.size)
    AudioObjectGetPropertyData(object, &place, 0, nil, &size, &value)
    return value
}
let device = read(AudioObjectID(kAudioObjectSystemObject), kAudioHardwarePropertyDefaultOutputDevice, AudioObjectID(0))
let name = read(device, kAudioObjectPropertyName, "" as CFString), rate = read(device, kAudioDevicePropertyNominalSampleRate, 0.0), runs = read(device, kAudioDevicePropertyDeviceIsRunningSomewhere, UInt32(0))
if CommandLine.arguments.count > 1 { print("\(name) \(Int(rate)) Hz, \(runs == 0 ? "at rest" : "playing")") }
exit(runs == 0 ? 0 : 1)
