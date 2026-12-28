### Problems with incoming links, commands and scripts

## Reading a link. $scheme is a scheme such as https, without the colon.

link-no-text = the link is empty
# $why is the parser message.
link-invalid = not a link: { $why }
link-refused-scheme = links with the scheme { $scheme }: are not opened
link-file-path = it is the path of a file

## Following a shortened link

# $host is a host name.
expand-duplicate = { $host } appears twice
# $max_steps is the maximum number of redirects.
expand-too-many = more than { $max_steps } redirects
# $target is quoted. $error comes from the parser.
expand-invalid = the server redirects to { $target }: { $error }
expand-scheme = the server redirects to a { $scheme }: link

## In the log or a notification

source-not-said = the sender did not say
# Stands in for a private or unrecognized link. Never disclose its address.
address-hidden = A link
# Stands in for a file whose name should not be shown.
address-file = A file

## Scripts and automation. $error comes from the parser.

# $text is quoted and escaped.
script-bad-link = the script returned { $text }: { $error }
context-invalid = it is not JSON: { $error }
# Keep schema_version as written.
context-no-version = it has no schema_version, so it is not a context of Viareto
context-not-ours = it is not a context of Viareto: { $error }
# $version is the file version. $schema_version is the supported version.
context-version = it has version { $version }, and this program knows version { $schema_version }

## Commands in a viareto: link. Keep parameter names, values and symbols as written.
## $name is a command or parameter, $value is a parameter value.

command-empty = it has no command
command-fragment = there is a "#" in it. A link inside a command has to be percent-encoded
command-no-link = it has no link to open
command-other-computer = the file is on another computer
command-no-private-profile = a private window has no profile
command-picker-app = it asks for the picker and names an app at the same time
command-unknown = there is no command "{ $name }"
command-parameter = the command has no parameter "{ $name }". A link inside it has to be percent-encoded
command-twice = "{ $name }" is there twice
command-switch = "{ $name }" is 1 or 0, not "{ $value }"
command-sender = "from" is "extension", "share" or not there, not "{ $value }"
# $most_links is the maximum number of links.
command-too-many = it has more than { $most_links } links
# $link is a shortened address. $error is the reason.
command-bad-link = "{ $link }" does not open: { $error }
command-scheme = it can open web pages and files, but no { $scheme }: link
# $own_scheme is viareto, without the colon.
command-nested = it has another { $own_scheme }: link inside
command-needs-app = "{ $name }" needs "app" with the name of the browser
# $app is an app name.
command-file-in-app = it can open a file in a browser only, and { $app } is none
