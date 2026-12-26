#!/bin/bash
# Pictures of the windows with two pixels for a point, on a disposable Mac of GitHub Actions.
mkdir -p pics t; cat > t/modes.swift <<'S'
import CoreGraphics
let d = CGMainDisplayID(); let all = CGDisplayCopyAllDisplayModes(d, [kCGDisplayShowDuplicateLowResolutionModes: true] as CFDictionary) as! [CGDisplayMode]
for m in all { print("  \(m.width)x\(m.height) in \(m.pixelWidth)x\(m.pixelHeight) usable \(m.isUsableForDesktopGUI())") }
let sharp = all.filter { $0.pixelWidth == $0.width * 2 && $0.isUsableForDesktopGUI() }.max { $0.height < $1.height }
if let sharp { print("takes \(sharp.width)x\(sharp.height)", CGDisplaySetDisplayMode(d, sharp, nil).rawValue) } else { print("no sharp mode") }
import Foundation
sleep(2); print("now", CGDisplayCopyDisplayMode(d)!.width, CGDisplayCopyDisplayMode(d)!.pixelWidth)
S
swiftc -o t/modes t/modes.swift 2>&1 | grep error; t/modes &
sleep 3; cargo test -q -p viareto --all-features --test windows -- pictures "$PWD/pics" 2>&1 | tail -4; wait
