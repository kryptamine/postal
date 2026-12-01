import Foundation

/// Starts `work` and turns the main run loop until it calls back with an
/// exit status: the answer may come on that loop.
func awaitStatus(_ work: (@escaping (Int32) -> Void) -> Void) -> Int32 {
    var status: Int32?
    work { answer in DispatchQueue.main.async { status = answer } }
    while status == nil {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    }
    return status!
}
