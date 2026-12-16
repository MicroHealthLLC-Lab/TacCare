// The iPhone half of TacCare's phone plugin. Nothing here logs keys, record content,
// or anything recognized from a picture.
//
// Keys: two P-256 keys in the Secure Enclave. Their public halves encrypt, so sealing
// never prompts.
//   taccare.device  no prompt, this device only. Seals the PIN wrap.
//   taccare.bio     Face ID or Touch ID on every use. A new face or finger kills it.
import LocalAuthentication
import Network
import PDFKit
import Security
import SwiftRs
import Tauri
import UIKit
import Vision
import WebKit

struct DataArgs: Decodable { let data: String }
struct MsArgs: Decodable { let ms: Int }
struct SeeArgs: Decodable { let jpeg: String; let codes: Bool? }
struct PdfArgs: Decodable { let pdf: String }
struct ShareArgs: Decodable { let name: String; let mime: String; let data: String }
struct HostArgs: Decodable { let tag: String; let number: String }
struct TextArgs: Decodable { let text: String }
struct LineArgs: Decodable { let id: Int?; let ms: Int?; let data: String? }
struct PathArgs: Decodable { let path: String }
struct AskArgs: Decodable { let jpeg: String; let prompt: String }
struct HandlerArgs: Decodable { let handler: Channel }

private let deviceTag = Data("taccare.device".utf8)
private let bioTag = Data("taccare.bio".utf8)
private let ecies: SecKeyAlgorithm = .eciesEncryptionCofactorVariableIVX963SHA256AESGCM

struct Coded: Error { let code: String; let message: String }

#if targetEnvironment(simulator)
private let isSimulator = true
#else
private let isSimulator = false
#endif

class TacCarePlugin: Plugin {
  private let gemma = Gemma()
  private let eyes = DispatchQueue(label: "taccare.vision", qos: .userInitiated)
  private let queue = DispatchQueue(label: "taccare.plugin", qos: .userInitiated)
  private let monitor = NWPathMonitor()
  private var path: NWPath?
  private var cover: UIView?
  private var lowMemory: [Channel] = []

  @objc public override func load(webview: WKWebView) {
    monitor.pathUpdateHandler = { [weak self] p in self?.path = p }
    monitor.start(queue: DispatchQueue(label: "taccare.path"))
    UIDevice.current.isBatteryMonitoringEnabled = true
    let c = NotificationCenter.default
    c.addObserver(self, selector: #selector(memoryWarning), name: UIApplication.didReceiveMemoryWarningNotification, object: nil)
    c.addObserver(self, selector: #selector(hide), name: UIApplication.willResignActiveNotification, object: nil)
    c.addObserver(self, selector: #selector(show), name: UIApplication.didBecomeActiveNotification, object: nil)
  }

  // MARK: keys

  private func makeKey(_ tag: Data, bio: Bool) throws -> SecKey {
    var flags: SecAccessControlCreateFlags = []
    #if !targetEnvironment(simulator)
      flags.insert(.privateKeyUsage)
    #endif
    if bio { flags.insert(.biometryCurrentSet) }
    var err: Unmanaged<CFError>?
    // The app must be able to wipe and record as soon as the phone itself is unlocked.
    guard let access = SecAccessControlCreateWithFlags(kCFAllocatorDefault, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, flags, &err) else {
      throw Coded(code: "unavailable", message: "This phone's secure storage refused the key.")
    }
    var attrs: [String: Any] = [
      kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom,
      kSecAttrKeySizeInBits as String: 256,
      kSecPrivateKeyAttrs as String: [
        kSecAttrIsPermanent as String: true, kSecAttrApplicationTag as String: tag, kSecAttrAccessControl as String: access,
      ] as [String: Any],
    ]
    #if !targetEnvironment(simulator)
      attrs[kSecAttrTokenID as String] = kSecAttrTokenIDSecureEnclave
    #endif
    guard let key = SecKeyCreateRandomKey(attrs as CFDictionary, &err) else {
      throw Coded(code: "unavailable", message: "This phone's secure storage refused the key.")
    }
    return key
  }

  private func findKey(_ tag: Data, _ context: LAContext? = nil) -> SecKey? {
    var q: [String: Any] = [
      kSecClass as String: kSecClassKey, kSecAttrApplicationTag as String: tag,
      kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom, kSecReturnRef as String: true,
    ]
    if let context = context { q[kSecUseAuthenticationContext as String] = context }
    var item: CFTypeRef?
    guard SecItemCopyMatching(q as CFDictionary, &item) == errSecSuccess, let found = item else { return nil }
    return (found as! SecKey)
  }

  private func dropKey(_ tag: Data) {
    SecItemDelete([kSecClass as String: kSecClassKey, kSecAttrApplicationTag as String: tag] as CFDictionary)
  }

  private func seal(_ key: SecKey, _ plain: Data) throws -> Data {
    var err: Unmanaged<CFError>?
    guard let pub = SecKeyCopyPublicKey(key), let out = SecKeyCreateEncryptedData(pub, ecies, plain as CFData, &err) else {
      throw Coded(code: "unavailable", message: "This phone's secure storage refused the key.")
    }
    return out as Data
  }

  private func open(_ key: SecKey, _ blob: Data, bio: Bool) throws -> Data {
    var err: Unmanaged<CFError>?
    if let out = SecKeyCreateDecryptedData(key, ecies, blob as CFData, &err) { return out as Data }
    guard bio else { throw Coded(code: "other", message: "This phone's secure storage refused the key.") }
    let code = (err?.takeRetainedValue()).map { CFErrorGetCode($0) } ?? 0
    let cancelled = [
      Int(errSecUserCanceled), LAError.userCancel.rawValue, LAError.appCancel.rawValue, LAError.systemCancel.rawValue,
      LAError.userFallback.rawValue, LAError.biometryLockout.rawValue, LAError.authenticationFailed.rawValue,
    ].contains(code)
    throw Coded(code: cancelled ? "cancelled" : "changed", message: "")
  }

  private func answer(_ invoke: Invoke, _ work: @escaping (Data) throws -> Data) throws {
    let args = try invoke.parseArgs(DataArgs.self)
    guard let data = Data(base64Encoded: args.data) else { return invoke.reject("Bad data.") }
    queue.async {
      do { invoke.resolve(["data": try work(data).base64EncodedString()]) } catch let e as Coded { invoke.reject(e.message, code: e.code) } catch { invoke.reject("The phone refused that.") }
    }
  }

  @objc public func deviceSeal(_ invoke: Invoke) throws {
    try answer(invoke) { try self.seal(try self.findKey(deviceTag) ?? self.makeKey(deviceTag, bio: false), $0) }
  }
  @objc public func deviceOpen(_ invoke: Invoke) throws {
    try answer(invoke) {
      guard let k = self.findKey(deviceTag) else { throw Coded(code: "other", message: "This phone's key is gone.") }
      return try self.open(k, $0, bio: false)
    }
  }
  @objc public func bioSeal(_ invoke: Invoke) throws {
    try answer(invoke) {
      self.dropKey(bioTag)
      return try self.seal(try self.makeKey(bioTag, bio: true), $0)
    }
  }
  @objc public func bioOpen(_ invoke: Invoke) throws {
    try answer(invoke) {
      let c = LAContext()
      c.localizedReason = "Unlock TacCare"
      c.localizedFallbackTitle = "Use PIN"
      guard let k = self.findKey(bioTag, c) else { throw Coded(code: "changed", message: "") }
      return try self.open(k, $0, bio: true)
    }
  }
  @objc public func destroyKeys(_ invoke: Invoke) throws {
    dropKey(deviceTag)
    dropKey(bioTag)
    invoke.resolve()
  }

  @objc public func clearWebData(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      let fm = FileManager.default
      for f in (try? fm.contentsOfDirectory(at: fm.temporaryDirectory, includingPropertiesForKeys: nil)) ?? [] { try? fm.removeItem(at: f) }
      WKWebsiteDataStore.default().removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast) { invoke.resolve() }
    }
  }

  /// ready, none (nothing added yet), denied (turned off for TacCare) or no.
  private func bioState() -> String {
    var err: NSError?
    if LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &err) { return "ready" }
    switch err?.code {
    case LAError.biometryLockout.rawValue: return "ready"
    case LAError.biometryNotEnrolled.rawValue, LAError.passcodeNotSet.rawValue: return "none"
    case LAError.biometryNotAvailable.rawValue: return LAContext().biometryType == .none ? "no" : "denied"
    default: return "no"
    }
  }

  /// iOS opens only TacCare's own page in Settings, where Face ID can be allowed.
  @objc public func bioEnroll(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      if let u = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(u) }
      invoke.resolve()
    }
  }

  // MARK: the phone

  @objc public func info(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      let d = UIDevice.current
      let p = ProcessInfo.processInfo
      invoke.resolve([
        "ram_mb": Int(p.physicalMemory / 1_048_576),
        "free_mb": Int(os_proc_available_memory() / 1_048_576),
        "bio": self.bioState(),
        "online": self.path?.status == .satisfied,
        "wifi": self.path?.usesInterfaceType(.wifi) == true || self.path?.usesInterfaceType(.wiredEthernet) == true,
        "battery": Double(d.batteryLevel),
        "charging": d.batteryState == .charging || d.batteryState == .full,
        "hot": p.thermalState == .serious || p.thermalState == .critical,
        "model": d.model,
      ])
    }
  }

  /// iOS has no way to block screenshots. The app switcher picture is always covered.
  @objc public func secureScreen(_ invoke: Invoke) throws { invoke.resolve() }

  @objc public func haptic(_ invoke: Invoke) throws {
    let ms = try invoke.parseArgs(MsArgs.self).ms
    DispatchQueue.main.async {
      if ms >= 60 { UINotificationFeedbackGenerator().notificationOccurred(.success) } else { UIImpactFeedbackGenerator(style: ms > 15 ? .medium : .light).impactOccurred() }
      invoke.resolve()
    }
  }

  @objc public func onLowMemory(_ invoke: Invoke) throws {
    lowMemory.append(try invoke.parseArgs(HandlerArgs.self).handler)
    invoke.resolve()
  }
  @objc private func memoryWarning() { dropVision(); lowMemory.forEach { $0.send([:]) } }

  @objc public func share(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(ShareArgs.self)
    guard let data = Data(base64Encoded: a.data) else { return invoke.reject("That file could not be shared.") }
    let url = FileManager.default.temporaryDirectory.appendingPathComponent(a.name.replacingOccurrences(of: "/", with: "_"))
    try data.write(to: url, options: .completeFileProtection)
    DispatchQueue.main.async {
      let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
      sheet.completionWithItemsHandler = { _, _, _, _ in try? FileManager.default.removeItem(at: url) }
      guard let root = self.manager.viewController else { return invoke.reject("That file could not be shared.") }
      sheet.popoverPresentationController?.sourceView = root.view
      sheet.popoverPresentationController?.sourceRect = CGRect(x: root.view.bounds.midX, y: root.view.bounds.maxY - 80, width: 1, height: 1)
      root.present(sheet, animated: true)
      invoke.resolve()
    }
  }

  @objc private func hide() {
    guard cover == nil, let w = UIApplication.shared.windows.first(where: { $0.isKeyWindow }) else { return }
    let v = UIView(frame: w.bounds)
    v.backgroundColor = UIColor(red: 0.235, green: 0.275, blue: 0.22, alpha: 1)
    v.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    w.addSubview(v)
    cover = v
  }
  @objc private func show() {
    cover?.removeFromSuperview()
    cover = nil
  }

  // MARK: recognition

  private func look(_ img: CGImage, codes: Bool, down: CGFloat, _ outCodes: inout [String], _ outLines: inout [JsonObject]) throws {
    let b = VNDetectBarcodesRequest()
    let t = VNRecognizeTextRequest()
    t.recognitionLevel = .accurate
    // Names, ID numbers and blood types must come back as printed, not as dictionary words.
    t.usesLanguageCorrection = false
    try VNImageRequestHandler(cgImage: img).perform(codes ? [b] : [b, t])
    outCodes += (b.results ?? []).compactMap { $0.payloadStringValue }
    let (w, h) = (CGFloat(img.width), CGFloat(img.height))
    for o in t.results ?? [] {
      guard let s = o.topCandidates(1).first?.string else { continue }
      let r = o.boundingBox
      outLines.append(["text": s, "x": Double(r.minX * w), "y": Double((1 - r.maxY) * h + down), "w": Double(r.width * w), "h": Double(r.height * h)])
    }
  }

  @objc public func recognize(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(SeeArgs.self)
    queue.async {
      var (c, l): ([String], [JsonObject]) = ([], [])
      guard let d = Data(base64Encoded: a.jpeg), let img = UIImage(data: d)?.cgImage, (try? self.look(img, codes: a.codes ?? false, down: 0, &c, &l)) != nil else {
        return invoke.reject("The picture could not be read.")
      }
      invoke.resolve(["barcodes": c, "lines": l])
    }
  }

  @objc public func readPdf(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(PdfArgs.self)
    queue.async {
      guard let d = Data(base64Encoded: a.pdf), let pdf = PDFDocument(data: d), !pdf.isLocked else {
        return invoke.reject("That PDF could not be read. It may be password protected.")
      }
      var (c, l): ([String], [JsonObject]) = ([], [])
      var down: CGFloat = 0
      for n in 0..<min(pdf.pageCount, 20) {
        guard let p = pdf.page(at: n) else { continue }
        let size = p.bounds(for: .mediaBox).size
        let k = 2000 / max(size.width, 1)
        let img = p.thumbnail(of: CGSize(width: 2000, height: size.height * k), for: .mediaBox)
        if let g = img.cgImage {
          try? self.look(g, codes: false, down: down, &c, &l)
          down += CGFloat(g.height)
        }
      }
      invoke.resolve(["barcodes": c, "lines": l])
    }
  }

  // MARK: other phones

  private lazy var radio = Radio()
  private let link = DispatchQueue(label: "taccare.link", qos: .userInitiated, attributes: .concurrent)
  private func net(_ invoke: Invoke, _ f: @escaping () throws -> JsonObject) {
    link.async { do { invoke.resolve(try f()) } catch { invoke.reject((error as? RadioFault)?.words ?? "Bluetooth failed.") } }
  }
  // Tapping phones is not offered here: an iPhone cannot act as a tag.
  @objc public func linkReady(_ invoke: Invoke) throws { net(invoke) { ["state": self.radio.state(), "nfc": false] } }
  @objc public func linkHost(_ invoke: Invoke) throws { let a = try invoke.parseArgs(HostArgs.self); net(invoke) { ["psm": try self.radio.host(a.tag, a.number)] } }
  @objc public func linkOffer(_ invoke: Invoke) throws { invoke.resolve() }
  @objc public func linkKnock(_ invoke: Invoke) throws { let a = try invoke.parseArgs(LineArgs.self); net(invoke) { ["id": self.radio.knock(a.ms ?? 500)] } }
  @objc public func linkFind(_ invoke: Invoke) throws { net(invoke) { try self.radio.find(); return [:] } }
  @objc public func linkFound(_ invoke: Invoke) throws { net(invoke) { ["beacons": self.radio.found(), "ticket": ""] } }
  @objc public func linkJoin(_ invoke: Invoke) throws { let a = try invoke.parseArgs(TextArgs.self); net(invoke) { ["id": try self.radio.join(a.text)] } }
  @objc public func linkRead(_ invoke: Invoke) throws { let a = try invoke.parseArgs(LineArgs.self); net(invoke) { ["data": self.radio.read(a.id ?? 0, a.ms ?? 0)?.base64EncodedString() ?? ""] } }
  @objc public func linkWrite(_ invoke: Invoke) throws { let a = try invoke.parseArgs(LineArgs.self); net(invoke) { try self.radio.write(a.id ?? 0, Data(base64Encoded: a.data ?? "") ?? Data()); return [:] } }
  @objc public func linkClose(_ invoke: Invoke) throws { let a = try invoke.parseArgs(LineArgs.self); net(invoke) { self.radio.close(a.id ?? 0); return [:] } }
  @objc public func linkStop(_ invoke: Invoke) throws { net(invoke) { self.radio.stop(); return [:] } }

  // MARK: voice

  private lazy var voice = Voice()
  @objc public func speak(_ invoke: Invoke) throws {
    let t = try invoke.parseArgs(TextArgs.self).text
    DispatchQueue.main.async { self.voice.say(t) { ok in invoke.resolve(["done": ok]) } }
  }
  @objc public func hush(_ invoke: Invoke) throws { DispatchQueue.main.async { self.voice.hush(); invoke.resolve() } }

  // MARK: photo model

  // Own queue: an answer takes seconds, and keys and scanning must not wait for it.
  @objc public func visionLoad(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(PathArgs.self)
    eyes.async {
      // Below this the system closes the app while the model loads.
      guard self.gemma.loaded || os_proc_available_memory() > 1_800_000_000 || isSimulator else { return invoke.reject("Not enough free memory.", code: "memory") }
      do { try self.gemma.load(a.path); invoke.resolve() } catch { self.gemma.unload(); invoke.reject("The photo model did not start.", code: "failed") }
    }
  }
  @objc public func visionAsk(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(AskArgs.self)
    eyes.async {
      do { invoke.resolve(["text": try self.gemma.ask(a.jpeg, a.prompt)]) } catch { invoke.reject("The photo model gave no answer.", code: "failed") }
    }
  }
  @objc public func visionUnload(_ invoke: Invoke) throws {
    gemma.stop()
    eyes.async { self.gemma.unload(); invoke.resolve() }
  }
  /// The graphics chip may not be used in the background, and memory is needed elsewhere.
  @objc private func dropVision() {
    gemma.stop()
    eyes.async { self.gemma.unload() }
  }
}

@_cdecl("init_plugin_taccare")
func initPlugin() -> Plugin { return TacCarePlugin() }
