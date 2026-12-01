import AppKit

let defaults = UserDefaults.standard
let mailto = URL(string: "mailto:")!
// The app's identifier before it sent notifications; its preferences move here.
let formerDefaults = UserDefaults(suiteName: "dev.postalmail.mailto")

/// Runs `postal open-in-terminal <link>`, the link one argument through no
/// shell; postal picks the terminal.
func openInTerminal(link: String) {
    guard let postal = defaults.string(forKey: "postal") else {
        NSLog("postal: a link came, but `postal setup-mailto` named no postal")
        return
    }

    let process = Process()
    process.executableURL = URL(fileURLWithPath: postal)
    process.arguments = ["open-in-terminal", link]
    do {
        try process.run()
        process.waitUntilExit()
    } catch {
        NSLog("postal: cannot run \(postal): \(error)")
    }
}

/// Makes this app the handler, `postal` the binary it runs, and keeps the
/// handler it replaces for `unregister`.
func register(postal: String) -> Int32 {
    let app = Bundle.main.bundleURL
    // The handler kept under the former identifier comes first: the scheme
    // now points at no app of that identifier.
    if let kept = formerDefaults?.string(forKey: "previous") {
        defaults.set(kept, forKey: "previous")
    } else if let previous = NSWorkspace.shared.urlForApplication(toOpen: mailto),
        previous.standardizedFileURL != app.standardizedFileURL
    {
        defaults.set(previous.path, forKey: "previous")
    }
    formerDefaults?.removeObject(forKey: "postal")
    formerDefaults?.removeObject(forKey: "previous")

    defaults.set(postal, forKey: "postal")
    LSRegisterURL(app as CFURL, true)
    return setDefault(app)
}

/// Gives the links back to the handler `register` replaced, Mail without one.
func unregister() -> Int32 {
    let previous = defaults.string(forKey: "previous").map { URL(fileURLWithPath: $0) }
    let mail = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.mail")
    let status = (previous ?? mail).map(setDefault) ?? 0
    defaults.removeObject(forKey: "postal")
    defaults.removeObject(forKey: "previous")
    return status
}

func setDefault(_ app: URL) -> Int32 {
    awaitStatus { done in
        NSWorkspace.shared.setDefaultApplication(at: app, toOpenURLsWithScheme: "mailto") { error in
            if let error {
                FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
            }
            done(error == nil ? 0 : 1)
        }
    }
}
