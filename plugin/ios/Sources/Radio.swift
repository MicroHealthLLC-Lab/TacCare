// Short-range links between phones running TacCare: the iPhone half of Radio.kt, which
// explains the design. Moves bytes only; crates/link encrypts them first.
//
// iOS does not let an app announce data, so the eight bytes go in the name as "TC" + hex.
import CoreBluetooth
import Foundation

private let service = CBUUID(string: "6f2b7a10-5c1e-4d0a-9b7e-7acca2e00002")

struct RadioFault: Error { let words: String }

/// One open channel. Its streams run on their own thread.
private final class Line: NSObject, StreamDelegate {
  private let channel: CBL2CAPChannel
  private let lock = NSCondition()
  private var got = Data()
  private var waiting = Data()
  private(set) var open = true
  private var loop: RunLoop?

  init(_ c: CBL2CAPChannel) {
    channel = c
    super.init()
    let t = Thread { [self] in
      loop = RunLoop.current
      for s in [c.inputStream as Stream?, c.outputStream as Stream?].compactMap({ $0 }) { s.delegate = self; s.schedule(in: .current, forMode: .default); s.open() }
      while open && RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.25)) {}
      c.inputStream?.close(); c.outputStream?.close()
    }
    t.qualityOfService = .userInitiated
    t.start()
  }

  func stream(_ s: Stream, handle e: Stream.Event) {
    switch e {
    case .hasBytesAvailable:
      guard let i = s as? InputStream else { return }
      var b = [UInt8](repeating: 0, count: 8192)
      while i.hasBytesAvailable { let n = i.read(&b, maxLength: b.count); if n <= 0 { break }; lock.lock(); got.append(contentsOf: b[0..<n]); lock.broadcast(); lock.unlock() }
    case .hasSpaceAvailable: push()
    case .endEncountered, .errorOccurred: shut()
    default: break
    }
  }
  private func push() {
    lock.lock(); defer { lock.unlock() }
    guard let o = channel.outputStream else { return }
    while !waiting.isEmpty && o.hasSpaceAvailable {
      let n = waiting.withUnsafeBytes { o.write($0.bindMemory(to: UInt8.self).baseAddress!, maxLength: min(waiting.count, 8192)) }
      if n <= 0 { break }
      waiting.removeFirst(n)
    }
    lock.broadcast()
  }
  func read(_ ms: Int) -> Data? {
    let end = Date(timeIntervalSinceNow: Double(ms) / 1000)
    lock.lock(); defer { lock.unlock() }
    while got.isEmpty && open { if !lock.wait(until: end) { return nil } }
    if got.isEmpty { return nil }
    defer { got = Data() }
    return got
  }
  /// Waits for room, so that a whole photo is never queued in memory.
  func write(_ d: Data) throws {
    lock.lock(); waiting.append(d); lock.unlock()
    loop?.perform { [weak self] in self?.push() }
    let end = Date(timeIntervalSinceNow: 25)
    lock.lock(); defer { lock.unlock() }
    while waiting.count > 65_536 && open { if !lock.wait(until: end) { break } }
    if !open || waiting.count > 65_536 { throw RadioFault(words: "closed") }
  }
  func shut() {
    // Let the last message leave before closing.
    for _ in 0..<20 { lock.lock(); let left = waiting.count; lock.unlock(); if left == 0 || !open { break }; Thread.sleep(forTimeInterval: 0.05) }
    lock.lock(); open = false; lock.broadcast(); lock.unlock()
  }
}

final class Radio: NSObject, CBPeripheralManagerDelegate, CBCentralManagerDelegate, CBPeripheralDelegate {
  private let queue = DispatchQueue(label: "taccare.radio")
  private let lock = NSCondition()
  private var giver: CBPeripheralManager?
  private var finder: CBCentralManager?
  private var psm: CBL2CAPPSM = 0
  private var fault: String?
  private var lines: [Int: Line] = [:]
  private var knocks: [Int] = []
  private var next = 1
  private var near: [String: (CBPeripheral, String, Int, Date)] = [:]
  private var joined: Int?

  private func wait(_ s: Double, _ ok: () -> Bool) -> Bool {
    let end = Date(timeIntervalSinceNow: s)
    lock.lock(); defer { lock.unlock() }
    while !ok() { if !lock.wait(until: end) { return ok() } }
    return true
  }
  private func tell(_ f: () -> Void) { lock.lock(); f(); lock.broadcast(); lock.unlock() }

  /// ready, off, denied or no. Creating the manager is what makes iOS ask.
  func state() -> String {
    if finder == nil { finder = CBCentralManager(delegate: self, queue: queue, options: [CBCentralManagerOptionShowPowerAlertKey: true]) }
    _ = wait(30) { finder!.state != .unknown && finder!.state != .resetting }
    switch finder!.state { case .poweredOn: return "ready"; case .unauthorized: return "denied"; case .unsupported: return "no"; default: return "off" }
  }
  func centralManagerDidUpdateState(_: CBCentralManager) { tell {} }
  func peripheralManagerDidUpdateState(_: CBPeripheralManager) { tell {} }

  func host(_ tag: String, _ number: String) throws -> Int {
    tell { psm = 0; fault = nil; knocks = [] }
    let g = CBPeripheralManager(delegate: self, queue: queue)
    giver = g
    guard wait(10, { g.state == .poweredOn }) else { throw RadioFault(words: "Turn on Bluetooth.") }
    // The channel itself is not encrypted: everything sent through it already is.
    g.publishL2CAPChannel(withEncryption: false)
    guard wait(6, { psm != 0 || fault != nil }), psm != 0 else { throw RadioFault(words: "Bluetooth did not start. Turn it off and on again.") }
    g.startAdvertising([CBAdvertisementDataServiceUUIDsKey: [service], CBAdvertisementDataLocalNameKey: "TC" + tag + String(format: "%04x", Int(psm)) + number])
    return Int(psm)
  }
  func peripheralManager(_: CBPeripheralManager, didPublishL2CAPChannel p: CBL2CAPPSM, error: Error?) { tell { if let e = error { fault = e.localizedDescription } else { psm = p } } }
  func peripheralManager(_: CBPeripheralManager, didOpen c: CBL2CAPChannel?, error: Error?) { if let c = c { let id = keep(c); tell { knocks.append(id) } } }
  private func keep(_ c: CBL2CAPChannel) -> Int { let l = Line(c); lock.lock(); defer { lock.unlock() }; let id = next; next += 1; lines[id] = l; return id }
  func knock(_ ms: Int) -> Int { _ = wait(Double(ms) / 1000) { !knocks.isEmpty }; lock.lock(); defer { lock.unlock() }; return knocks.isEmpty ? 0 : knocks.removeFirst() }

  func find() throws {
    guard state() == "ready" else { throw RadioFault(words: "Turn on Bluetooth.") }
    tell { near = [:] }
    finder!.scanForPeripherals(withServices: [service], options: [CBCentralManagerScanOptionAllowDuplicatesKey: true])
  }
  func centralManager(_: CBCentralManager, didDiscover p: CBPeripheral, advertisementData d: [String: Any], rssi: NSNumber) {
    var hex = (d[CBAdvertisementDataServiceDataKey] as? [CBUUID: Data])?[service].map { $0.map { String(format: "%02x", $0) }.joined() }
    if hex == nil, let n = d[CBAdvertisementDataLocalNameKey] as? String, n.hasPrefix("TC") { hex = String(n.dropFirst(2)) }
    guard let h = hex, h.count == 16, h.allSatisfy({ $0.isHexDigit }) else { return }
    tell { near[String(h.prefix(8))] = (p, h, rssi.intValue, Date()) }
  }
  func found() -> [String] { lock.lock(); defer { lock.unlock() }; return near.values.filter { $0.3.timeIntervalSinceNow > -8 }.sorted { $0.2 > $1.2 }.map { $0.1 } }

  func join(_ tag: String) throws -> Int {
    lock.lock(); let n = near[tag]; joined = nil; fault = nil; lock.unlock()
    guard let n = n, let want = UInt16(n.1.dropFirst(8).prefix(4), radix: 16) else { throw RadioFault(words: "That phone is gone. Hold them close and try again.") }
    finder?.stopScan()
    wanted = want
    n.0.delegate = self
    finder?.connect(n.0)
    let ok = wait(12) { joined != nil || fault != nil }
    guard ok, let id = joined else { finder?.cancelPeripheralConnection(n.0); throw RadioFault(words: "The other phone did not answer. Hold them close and try again.") }
    return id
  }
  private var wanted: CBL2CAPPSM = 0
  func centralManager(_: CBCentralManager, didConnect p: CBPeripheral) { p.openL2CAPChannel(wanted) }
  func centralManager(_: CBCentralManager, didFailToConnect _: CBPeripheral, error: Error?) { tell { fault = error?.localizedDescription ?? "failed" } }
  func peripheral(_: CBPeripheral, didOpen c: CBL2CAPChannel?, error: Error?) { if let c = c { let id = keep(c); tell { joined = id } } else { tell { fault = error?.localizedDescription ?? "failed" } } }

  private func line(_ id: Int) -> Line? { lock.lock(); defer { lock.unlock() }; return lines[id] }
  func read(_ id: Int, _ ms: Int) -> Data? { line(id)?.read(ms) }
  func write(_ id: Int, _ d: Data) throws { guard let l = line(id), l.open else { throw RadioFault(words: "closed") }; try l.write(d) }
  func close(_ id: Int) { lock.lock(); let l = lines.removeValue(forKey: id); lock.unlock(); l?.shut() }
  func stop() {
    giver?.stopAdvertising(); if psm != 0 { giver?.unpublishL2CAPChannel(psm) }; giver = nil
    if finder?.state == .poweredOn { finder?.stopScan() }
    lock.lock(); let all = lines.values; lines = [:]; near = [:]; knocks = []; psm = 0; lock.unlock()
    all.forEach { $0.shut() }
  }
}
