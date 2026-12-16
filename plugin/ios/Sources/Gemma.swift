// Gemma on the iPhone, through Google's LiteRT-LM C library. Holds over a gigabyte while
// loaded, so it is loaded late and dropped early. Same settings as Vision.kt on Android.
import CLiteRTLM
import Foundation

final class Gemma {
  struct Failed: Error { let what: String }

  private var engine: OpaquePointer?
  private let lock = NSLock()
  private var running: OpaquePointer?

  private func check(_ s: LiteRtLmStatusCode, _ what: String) throws {
    if s != kLiteRtLmStatusOk { throw Failed(what: what) }
  }
  private func make(_ what: String, _ f: (UnsafeMutablePointer<OpaquePointer?>) -> LiteRtLmStatusCode) throws -> OpaquePointer {
    var p: OpaquePointer?
    try check(f(&p), what)
    guard let p else { throw Failed(what: what) }
    return p
  }

  var loaded: Bool { engine != nil }

  func load(_ path: String) throws {
    if engine != nil { return }
    let cache = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("vision")
    try FileManager.default.createDirectory(at: cache, withIntermediateDirectories: true)
    func start(_ chip: String) throws -> OpaquePointer {
      let s = try make("settings") { litert_lm_engine_settings_create(path, chip, chip, nil, $0) }
      defer { litert_lm_engine_settings_delete(s) }
      try check(litert_lm_engine_settings_set_max_num_tokens(s, 2048), "tokens")
      try check(litert_lm_engine_settings_set_cache_dir(s, cache.path), "cache")
      return try make("engine") { litert_lm_engine_create(s, $0) }
    }
    #if targetEnvironment(simulator)
    engine = try start("cpu")
    #else
    do { engine = try start("gpu") } catch { engine = try start("cpu") }
    #endif
  }

  func ask(_ jpeg: String, _ prompt: String) throws -> String {
    guard let engine else { throw Failed(what: "not loaded") }
    // Always the likeliest word: the same photo has to give the same answer.
    let sampler = try make("sampler") { litert_lm_sampler_params_create(kLiteRtLmSamplerTypeTopP, $0) }
    defer { litert_lm_sampler_params_delete(sampler) }
    try check(litert_lm_sampler_params_set_top_k(sampler, 1), "top k")
    try check(litert_lm_sampler_params_set_top_p(sampler, 1), "top p")
    try check(litert_lm_sampler_params_set_temperature(sampler, 0), "temperature")
    let session = try make("session") { litert_lm_session_config_create($0) }
    defer { litert_lm_session_config_delete(session) }
    try check(litert_lm_session_config_set_sampler_params(session, sampler), "session sampler")
    let config = try make("config") { litert_lm_conversation_config_create($0) }
    defer { litert_lm_conversation_config_delete(config) }
    try check(litert_lm_conversation_config_set_session_config(config, session), "config session")
    let talk = try make("conversation") { litert_lm_conversation_create(engine, config, $0) }
    set(talk)
    defer { set(nil); litert_lm_conversation_delete(talk) }
    let args = try make("options") { litert_lm_conversation_optional_args_create($0) }
    defer { litert_lm_conversation_optional_args_delete(args) }
    try check(litert_lm_conversation_optional_args_set_max_output_tokens(args, 400), "length")

    let message: [String: Any] = ["role": "user", "content": (jpeg.isEmpty ? [] : [["type": "image", "blob": jpeg]]) + [["type": "text", "text": prompt]]]
    let text = String(decoding: try JSONSerialization.data(withJSONObject: message), as: UTF8.self)
    let reply = try make("answer") { litert_lm_conversation_send_message(talk, text, nil, args, $0) }
    defer { litert_lm_json_response_delete(reply) }
    var chars: UnsafePointer<CChar>?
    try check(litert_lm_json_response_get_string(reply, &chars), "answer text")
    guard let chars, let o = try JSONSerialization.jsonObject(with: Data(String(cString: chars).utf8)) as? [String: Any] else { throw Failed(what: "answer form") }
    if let s = o["content"] as? String { return s }
    return (o["content"] as? [[String: Any]] ?? []).compactMap { $0["text"] as? String }.joined()
  }

  private func set(_ c: OpaquePointer?) { lock.lock(); running = c; lock.unlock() }

  /// Ends an answer in progress so that unload does not wait for it. Safe from any thread.
  func stop() {
    lock.lock(); defer { lock.unlock() }
    if let running { _ = litert_lm_conversation_cancel_process(running) }
  }

  func unload() {
    if let e = engine { engine = nil; litert_lm_engine_delete(e) }
  }
}
