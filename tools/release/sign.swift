// Release operator tool for macOS. The private key stays in the login keychain.
// Run the compiled executable from the repository root.
import CryptoKit
import Foundation
import Security

typealias SigningKey = Curve25519.Signing.PrivateKey
let identity: [String: Any] = [
    kSecClass as String: kSecClassGenericPassword,
    kSecAttrService as String: "work.sovia.sovushka.release-signing.ed25519",
    kSecAttrAccount as String: "ComradeSovia/sovushka-cursor",
    kSecAttrSynchronizable as String: false
]
let publicFile = URL(fileURLWithPath: "packages/update/release.pub")
func fail(_ reason: String) -> Never {
    FileHandle.standardError.write(Data((reason + "\n").utf8))
    exit(1)
}

func signingKey(create: Bool) throws -> SigningKey {
    var query = identity
    query[kSecReturnData as String] = true
    query[kSecMatchLimit as String] = kSecMatchLimitOne
    var value: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &value)
    if status == errSecSuccess, let saved = value as? Data {
        return try SigningKey(rawRepresentation: saved)
    }
    guard status == errSecItemNotFound && create else {
        fail("Signing key unavailable in the login keychain (\(status)). No files signed.")
    }
    guard !FileManager.default.fileExists(atPath: publicFile.path) else {
        fail("Refusing to replace an existing release public key.")
    }
    let generated = SigningKey()
    var item = identity
    item[kSecValueData as String] = generated.rawRepresentation
    item[kSecAttrLabel as String] = "Sovushka Cursor release signing key"
    item[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    let result = SecItemAdd(item as CFDictionary, nil)
    guard result == errSecSuccess else { fail("Could not save the key in the login keychain (\(result)).") }
    return generated
}

let arguments = Array(CommandLine.arguments.dropFirst())
let setup = arguments == ["init"]
guard setup || (arguments.count == 2 && arguments.first == "sign") else {
    fail("Usage: sovushka-sign init | sovushka-sign sign <release directory>")
}
do {
    let signer = try signingKey(create: setup)
    let publicBytes = signer.publicKey.rawRepresentation
    let hex = publicBytes.map { String(format: "%02x", $0) }.joined() + "\n"
    if setup && !FileManager.default.fileExists(atPath: publicFile.path) {
        try Data(hex.utf8).write(to: publicFile, options: .withoutOverwriting)
    }
    guard try String(contentsOf: publicFile, encoding: .utf8) == hex else {
        fail("This key does not match the project's release public key.")
    }
    if setup {
        print("Release public key ready. The signing key stays in the login keychain.")
    } else {
        let folder = URL(fileURLWithPath: arguments[1], isDirectory: true)
        let manifest = try Data(contentsOf: folder.appendingPathComponent("Sovushka-update.txt"))
        guard manifest.count <= 4096,
              manifest.starts(with: Data("Sovushka Cursor update 1\n".utf8)) else {
            fail("Invalid update manifest.")
        }
        let signature = try signer.signature(for: manifest)
        guard signer.publicKey.isValidSignature(signature, for: manifest) else {
            fail("Signature validation failed.")
        }
        try signature.write(to: folder.appendingPathComponent("Sovushka-update.sig"), options: .withoutOverwriting)
        print("Signed and verified the update manifest.")
    }
} catch {
    fail("Signing failed. Check the keychain, public key and release files.")
}
