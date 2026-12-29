// The Shortcuts extension has its own entry point. The resource test
// builds the same actions into a host that only reads their strings.

import AppIntents
import ExtensionFoundation

@main
struct Extension: AppIntentsExtension {}
