// Writes 400 log lines a second, about what a Mac in use does, so that reading the log has something to skip.
import Foundation
import os
let log = Logger(subsystem: "test.noise", category: "noise")
var n = 0
while true { n += 1; log.log("noise \(n) in the log of a Mac in use"); usleep(2500) }
