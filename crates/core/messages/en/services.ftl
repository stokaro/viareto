### Services, browsers and modes

## Why a service cannot open its link in its own app

service-cannot-open = it cannot open such a link
service-no-workspace = it is not signed in to the workspace of the link
service-other-workspace = the link is not of this workspace
service-access = the system does not let Viareto read which workspaces it is signed in to
service-unreadable = the list of its workspaces cannot be read

## Browser definitions and Firefox profiles

# $found is the file version. $version is the supported version.
browser-file-version = it has the version { $found }, and this Viareto reads the version { $version }
# Fallback when Firefox supplies no name for a container. $number is its identifier.
browser-container = Container { $number }
# The names of a Firefox profile and a container inside it.
browser-container-profile = { $profile }, { $container }
# The built-in mode, shown beside the modes that the user has named.
mode-default = Default

## The console of a user script. The script’s own messages stay as they are.

console-truncated = The lines after this one were left out.
console-unknown = an error without a text
# $text comes from the script. $line is the line number in its source.
console-line = { $text } (line { $line })
