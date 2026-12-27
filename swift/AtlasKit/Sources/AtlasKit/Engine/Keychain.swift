import AtlasBridge
import Foundation
import Security

public typealias Keychain = AtlasBridge.Keychain
public typealias Media = AtlasBridge.Media

/// The system's keychain. Every entry is filed under the app's identifier. What is asked of it, and when, is the
/// engine's (`engine/src/keys.rs`). No error holds a secret.
public final class SystemKeychain: Keychain {
    private let service: String
    public init(service: String) { self.service = service }

    private func entry(_ account: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: account]
    }

    private func check(_ status: OSStatus) throws {
        guard status == errSecSuccess else { throw Refusal.Because(why: SecCopyErrorMessageString(status, nil) as String? ?? "keychain error \(status)") }
    }

    public func peek(account: String) throws -> String? {
        #if os(macOS)
        // This Mac keychain can ask the person before it hands something to an app it does not know. Not now.
        return try Self.unasked { try read(account: account) }
        #else
        return try read(account: account)
        #endif
    }

    public func read(account: String) throws -> String? {
        var found: CFTypeRef?
        let status = SecItemCopyMatching(entry(account).merging([kSecReturnData: true, kSecMatchLimit: kSecMatchLimitOne]) { $1 } as CFDictionary, &found)
        if status == errSecItemNotFound { return nil }
        try check(status)
        return (found as? Data).map { String(decoding: $0, as: UTF8.self) }
    }

    public func write(account: String, secret: String) throws {
        let data = [kSecValueData: Data(secret.utf8)] as [CFString: Any]
        let status = SecItemUpdate(entry(account) as CFDictionary, data as CFDictionary)
        guard status == errSecItemNotFound else { return try check(status) }
        try check(SecItemAdd(entry(account).merging(data) { $1 } as CFDictionary, nil))
    }

    public func remove(account: String) throws {
        let status = SecItemDelete(entry(account) as CFDictionary)
        if status != errSecItemNotFound { try check(status) }
    }

    #if os(macOS)
    private static let asking = NSLock()

    private static func unasked<T>(_ what: () throws -> T) throws -> T {
        try asking.withLock {
            var before = DarwinBoolean(true)
            SecKeychainGetUserInteractionAllowed(&before)
            SecKeychainSetUserInteractionAllowed(false)
            defer { SecKeychainSetUserInteractionAllowed(before.boolValue) }
            return try what()
        }
    }
    #endif
}
