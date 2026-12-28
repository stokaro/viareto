### Checking a rule or a file of rules

## In the rule editor

# Suggested name of a copy of the rule called $name.
rule-copy = { $name } copy
rule-no-name = the rule has no name
rule-no-condition = the rule has no condition: add a matcher or a source app
# $matcher is the position of the condition, starting at one.
rule-no-value = matcher { $matcher } has no value
# $matcher and $value are positions, starting at one. $why explains the problem.
rule-bad-value = matcher { $matcher }, value { $value }: { $why }
# $kind is the key used in the rule file.
rule-unknown-matcher = matcher { $matcher } has the type { $kind }, which this version does not know
# $join is the key used in the rule file.
rule-unknown-join = the conditions are joined by { $join }, which this version does not know
rule-exception = in the exceptions, { $problem }
rule-unknown-target = this version does not know the rule's destination
rule-missing-target = the rule has no destination on this system yet
rule-no-automation = the rule does not say which automation it runs

## An invalid value in a condition. $text and $kind include the quotes.

pattern-host = { $text } is not a host name
pattern-empty = the text is empty
# Keep none as written. $names lists the English key names accepted in the rule.
pattern-keys = { $text } names no keys: write none, or join { $names } with a plus sign
pattern-channel = no link comes by the way { $text }
pattern-unknown = unknown matcher type { $kind }
pattern-site = { $text } is not a name
# $name is a site name.
pattern-site-example = write the name without its ending, such as { $name }
pattern-too-large = the expression is too large

## Why a rule did not match

miss-unread = nobody looked at the window
miss-disabled = the rule is switched off
miss-mode = the rule is for another mode
miss-channel = the link arrived another way
miss-link = no matcher fits the link
miss-parameter = the link does not have the parameter with this value
miss-app = the click came from another app
miss-unknown = the source app is not known
miss-guess = the source app is a guess, which the rule does not accept
miss-keys = other keys were held
miss-title = the window has another title
miss-nothing = none of the conditions fits
miss-exception = an exception of the rule fits
# $why is the problem with the rule.
miss-broken = the rule cannot be used: { $why }
# $why comes from the system.
miss-keys-unknown = the held keys are not known: { $why }
miss-title-unknown = the title of the window is not known: { $why }

## A condition on a query parameter

pattern-parameter-missing = the name of the parameter is missing
# Keep account=work as an example.
pattern-parameter-one = write one parameter, such as account=work
# $name includes the quotes.
pattern-parameter-name = { $name } is not the name of a parameter

## Conditions that can never match

# Keep https:// and www. as written.
never-start = links are compared without https:// and www. at the start
never-contradiction = two conditions exclude each other
never-excepted = an exception takes all of its links
never-mode = the mode of the rule does not exist
never-airdrop = a link from AirDrop does not come from an app
never-handoff = a link from Handoff does not come from an app
never-clipboard = a link from the clipboard does not come from an app
# $key is the name of a modifier key.
never-key = the { $key } key opens the alternative browser before any rule
# $name is a query parameter.
never-removed = the parameter { $name } follows the user, and Viareto removes it before the rules see the link

## A warning in the rule editor. $why is an explanation. $name is a rule name.

review-no-match = No link matches: { $why }.
review-value = No link matches this condition: { $why }.
# Keep https:// and www. as written.
review-inside = Links are compared without https:// and www. at the start, so this matches only an address inside another link.
review-hidden = The rule “{ $name }” comes first and takes its links.
review-equal = The rule “{ $name }” does the same and comes first.
# $domain is an ending such as co.uk.
review-suffix = “{ $domain }” looks like an ending that many sites share. The rule takes all of them.
# $text is the text to find in a link.
review-short = “{ $text }” is short and is in many links.

## Importing a file of rules

# $size is the limit in megabytes.
file-too-large = The file is larger than { $size } MB.
# $why comes from the JSON reader.
file-not-json = The file cannot be read: { $why }.
file-not-rules = The file has no rules of Viareto.
# $version is a file format number.
file-newer = The file has format { $version } and needs a newer Viareto.
# $count exceeds the limit of $most_rules.
file-too-many = The file has { $count } rules. Viareto takes { $most_rules } from one file.
# A rule without a name. $number counts from one.
file-rule-number = Rule { $number }
file-no-mode = the file does not say what its mode is
# Between two problems in a list. Include the space.
list-semicolon = ;{" "}

## The sender asked for a destination by name. $name is an app or profile name. $browser is the name of a browser.

named-unknown = no installed browser or app that takes links is called "{ $name }"
named-several = several browsers or apps are called "{ $name }". Use the identity of one
named-no-profile = { $browser } has no profile "{ $name }"
named-many-profiles = { $browser } has several profiles with the name "{ $name }". Use the identity of one
named-profiles-unknown = the profiles of { $browser } cannot be read
# $app is an app name. $why explains why it cannot open links.
named-cannot-open = nothing opens in { $app }: { $why }
named-not-browser = it is no browser and has neither profiles nor private windows
