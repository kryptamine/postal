// Postal's mailto: handler on macOS: only an app receives a link from the
// system. It hands each link to `postal open-in-terminal` as one argument,
// through no shell; postal picks the terminal. See docs/adr/0034.
import AppKit

final class Opener: NSObject, NSApplicationDelegate {
    private var quitting: Timer?

    // Installed before launch ends, so the link that launched the app arrives.
    func applicationWillFinishLaunching(_: Notification) {
        NSAppleEventManager.shared().setEventHandler(
            self, andSelector: #selector(open(_:reply:)),
            forEventClass: AEEventClass(kInternetEventClass), andEventID: AEEventID(kAEGetURL))
        linger()
    }

    // The link as the event carries it: a URL would re-encode what it holds.
    @objc func open(_ event: NSAppleEventDescriptor, reply _: NSAppleEventDescriptor) {
        defer { linger() }
        if let link = event.paramDescriptor(forKeyword: keyDirectObject)?.stringValue {
            openInTerminal(link: link)
        }
    }

    // Quits once no link has come for a while, as links arrive one event each.
    private func linger() {
        quitting?.invalidate()
        quitting = Timer.scheduledTimer(withTimeInterval: 2, repeats: false) { _ in
            NSApp.terminate(nil)
        }
    }
}

let arguments = CommandLine.arguments.dropFirst()
switch (arguments.first, arguments.count) {
case ("register", 2): exit(register(postal: arguments.last!))
case ("unregister", 1): exit(unregister())
default:
    let app = NSApplication.shared
    let opener = Opener()
    app.delegate = opener
    app.setActivationPolicy(.prohibited)
    app.run()
}
