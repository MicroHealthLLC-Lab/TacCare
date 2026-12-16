// The phone's own voice, for Chat and Walk me through. Works with no network.
import AVFoundation

final class Voice: NSObject, AVSpeechSynthesizerDelegate {
  private let synth = AVSpeechSynthesizer()
  private var ends: [ObjectIdentifier: (Bool) -> Void] = [:]
  override init() { super.init(); synth.delegate = self }

  /// Main thread only. Calls back when the last word is out (true) or it was stopped.
  func say(_ text: String, _ done: @escaping (Bool) -> Void) {
    if synth.isSpeaking { synth.stopSpeaking(at: .immediate) }
    // Recording may have left the sound on the earpiece.
    let s = AVAudioSession.sharedInstance()
    try? s.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetooth, .duckOthers])
    try? s.setActive(true)
    let u = AVSpeechUtterance(string: text)
    u.voice = AVSpeechSynthesisVoice(language: "en-US")
    ends[ObjectIdentifier(u)] = done
    synth.speak(u)
  }
  func hush() { synth.stopSpeaking(at: .immediate) }
  private func end(_ u: AVSpeechUtterance, _ ok: Bool) { let id = ObjectIdentifier(u); DispatchQueue.main.async { self.ends.removeValue(forKey: id)?(ok) } }
  func speechSynthesizer(_: AVSpeechSynthesizer, didFinish u: AVSpeechUtterance) { end(u, true) }
  func speechSynthesizer(_: AVSpeechSynthesizer, didCancel u: AVSpeechUtterance) { end(u, false) }
}
