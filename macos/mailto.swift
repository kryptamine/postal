import AppKit

let defaults = UserDefaults.standard
let mailto = URL(string: "mailto:")!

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
    let previous = NSWorkspace.shared.urlForApplication(toOpen: mailto)
    if let previous, previous.standardizedFileURL != app.standardizedFileURL {
        defaults.set(previous.path, forKey: "previous")
    }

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

// The main run loop turns while waiting: the answer may come on it.
func setDefault(_ app: URL) -> Int32 {
    var status: Int32?
    NSWorkspace.shared.setDefaultApplication(at: app, toOpenURLsWithScheme: "mailto") { error in
        if let error {
            FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
        }
        DispatchQueue.main.async { status = error == nil ? 0 : 1 }
    }
    while status == nil {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    }
    return status!
}
