### Reading rules from other link routers

## Notes and refusals about the file

# $size is the limit in megabytes.
read-too-large = the file is larger than { $size } MB
# $count exceeds the limit of $most_rules.
read-too-many = it has { $count } rules, and Viareto takes { $most_rules } from one file
read-off = The rule is switched off.
# An app whose name is unknown.
read-unnamed = an app
# Suggested rule name. $first is the first condition, with $more others.
read-more = { $first } and { $more } more
# Suggested rule name. $app is an app name.
read-app = Links from { $app }
read-no-condition = it has no condition
# $why is the reason.
read-lost = One of its conditions stays behind: { $why }.
# Adds the final punctuation to the reason.
read-reason = { $why }.
# $name is another link router. $why is a complete sentence.
read-primary = The default browser of { $name } is not taken over: { $why }

## The settings of Browser Picker

read-picker-settings = these are no settings of Browser Picker
read-picker-order = Browser Picker takes the rule with the longest match. A regular expression has no fixed length, so check the order of these rules.
# $name is an app name.
read-picker-source = It is for links from { $name }. If nothing matches, choose the app again in the editor.
read-no-browser = it names no browser
# Browsers is the name of the app.
read-browsers-settings = these are no settings of Browsers

## Finding the problem in a file. $first, $last and $line are line numbers.

read-line = line { $first }
read-lines = lines { $first } to { $last }
read-bracket = a bracket that opens in line { $line } never closes
read-comment = the comment in line { $first } never ends
read-text = the text in line { $first } never ends
read-expression = the expression in line { $first } never ends
read-no-export = it exports no configuration

## Settings of Finicky. $place is a line number or range of lines.
## $number is a position, starting at one. $source is a regular expression.

finicky-not-readable = the configuration is code that Viareto cannot read without running it
finicky-not-finicky = it is no configuration of Finicky
finicky-changes = it changes links. A rule of Viareto does that with a script, and the later rules here see the link as it came
finicky-code-list = the list is code, and Viareto does not run it
finicky-incomplete = it has no match or no browser
finicky-code-rule = the rule is code, and Viareto does not run it
finicky-changed = Finicky also changes the link. The rule here does not.
finicky-host-expression = /{ $source }/ looks at the host alone, and an expression of Viareto at the whole link
finicky-nothing = Finicky opens nothing here, and Viareto does
finicky-several = it names several browsers
finicky-rewrite = Rewrite { $number } ({ $place })
finicky-rule = Rule { $number } ({ $place })
# $name is the key used in the file.
finicky-list = { $name } ({ $place })
finicky-match-function = the match in { $place } is a function
finicky-match-code = the match in { $place } is code
finicky-host-code = the host in { $place } is code
finicky-browser-function = the browser in { $place } is a function
finicky-browser-code = the browser in { $place } is code
finicky-no-name = its browser has no name

## The requested browser. $browser is its name. $text comes from the file.

# Two complete sentences, the earlier $first and the new $why.
read-both = { $first } { $why }
# $place is the line or lines.
read-code-argument = An argument in { $place } is code.
read-confirm = It starts its browser with “{ $text }”. Allow the arguments in the editor to use it.
read-no-arguments = The browser got “{ $text }” there, and Viareto cannot pass arguments to { $browser }.
read-no-private = Viareto cannot open a private window of { $browser }.
read-no-profile = { $browser } has no profile “{ $text }” here.
# $name is a Firefox container.
read-container = Viareto cannot open the container “{ $name }” of { $browser } here. It needs the browser extension for that.
read-not-found = “{ $text }” is not on this computer.

## Converting a condition. $pattern, $host, $text and $scheme come from the file.

read-pattern = Viareto has no condition like “{ $pattern }”, so it became a regular expression.
read-domain = It is about the hosts below { $host }. In Viareto it takes { $host } itself too.
read-scheme = it is about links that begin with { $scheme }:, and Viareto gets only web links
read-empty = the pattern is empty
# Keep the asterisk as written.
read-no-scheme = it has no scheme and no *, and Finicky compares such a pattern with the whole link, so it never matched
read-every-link = it matches every link, and a rule needs a condition
read-no-host = it has no host
read-port = Browsers compares the host without its port, so it never matched
read-unclosed-bracket = it has a [ without its other half
# Keep the opening brace as written.
read-unclosed-brace = it has a { "{" } without its other half
# Keep the backslash as written.
read-backslash = it ends with a \

## The meaning of an expression. $source is a regular expression. $text is the original pattern.

read-part-scheme = /{ $source }/ begins with another part of the scheme than Viareto can leave out
read-only-scheme = /{ $source }/ is only about the scheme
read-looks-at-scheme = /{ $source }/ looks at the scheme, and Viareto compares a link without it
read-starts-after = Viareto compares a link without its scheme and www., so the expression begins after them.
read-not-host = “{ $text }” is not a host
read-impossible = no link begins with “{ $text }”
read-new-start = Viareto compares a link without its scheme, so “{ $text }” is now the beginning of it.
read-whole-scheme = “{ $text }” is only about the scheme
