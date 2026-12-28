### Notices of the system, and the alerts and menu entries with the same
### content. A title is one line.

## The title for one link

# $place: the name of a browser, a profile or an app.
notice-opened = Opened in { $place }
# The place that was wanted did not work. $place: where the link opened.
notice-opened-instead = Opened in { $place } instead
# The rule says that such links do not open.
notice-dropped = A rule kept a link closed
# The rule says that such links are copied.
notice-copied = A rule copied a link
# Nothing took the link.
notice-failed = A link did not open

## The title for several links of the same moment. Every $count, $all and
## $failed is a number.

# Each of them.
notice-all-dropped = { $count ->
    [one] Your rules kept 1 link closed
   *[other] Your rules kept { $count } links closed
}
# Each of them.
notice-all-copied = { $count ->
    [one] Your rules copied 1 link
   *[other] Your rules copied { $count } links
}
# All in the same place. $place: the name of a browser, a profile or an app.
notice-all-in-one = { $count ->
    [one] 1 link opened in { $place }
   *[other] { $count } links opened in { $place }
}
# In several places.
notice-all-opened = { $count ->
    [one] 1 link opened
   *[other] { $count } links opened
}
# The others were copied or kept closed by a rule.
notice-some-opened = { $count } of { $all } links opened
# $failed: how many of $all did not go where a rule or the user wanted.
notice-some-failed = { $failed ->
    [one] 1 of { $all } links did not go where it should
   *[other] { $failed } of { $all } links did not go where they should
}
# None went where it should.
notice-all-failed = { $all ->
    [one] 1 link did not go where it should
   *[other] { $all } links did not go where they should
}

## The text of the notice. Sentences follow each other with a space.

# $address: a host or a whole address. $rule: the name of the rule that chose
# the place, by the user.
notice-by-rule = { $address }, by the rule “{ $rule }”.
# A service is Zoom, Slack and the like. $service: its name.
notice-by-service = { $address }, as a link of { $service }.
# The user held a key with the click. $key: its name, such as Shift.
notice-by-key = { $address }, because { $key } was held.
# The user chose the place in the picker.
notice-by-choice = { $address }, as you chose.
# The program that sent the link named the place.
notice-by-sender = { $address }, as its sender asked.
# One browser of several was taken. $picked: why this one, such as "it was
# running".
notice-by-picked = { $address }, because { $picked }.
# The rule named several browsers. $picked as above.
notice-by-rule-picked = { $address }, by the rule “{ $rule }”, because { $picked }.
notice-by-service-picked = { $address }, as a link of { $service }, because { $picked }.
notice-by-key-picked = { $address }, because { $key } was held and { $picked }.
notice-by-choice-picked = { $address }, as you chose, because { $picked }.
notice-by-sender-picked = { $address }, as its sender asked, because { $picked }.
# Several links. $count (number): how many a rule has copied.
notice-count-copied = Copied: { $count }.
# $count (number): how many a rule has kept closed.
notice-count-dropped = Kept closed by a rule: { $count }.
# $places: a list of the next message, with commas between.
notice-places = Opened: { $places }.
# $count (number): how many links opened in $place.
notice-place = { $count } in { $place }
# Between the parts of a list.
notice-list-comma = ,{" "}
# The user can open it in another browser as well.
notice-stays-one = The link stays open there if you open it elsewhere too.
notice-stays-many = The links stay open there if you open them elsewhere too.

## The buttons

# Shows the picker for the same links again.
notice-elsewhere = Open Elsewhere…
# Opens the rule that chose the place.
notice-edit-rule = Edit Rule…
# Opens the list of the rules, because several chose.
notice-show-rules = Show Rules…
# Opens the page of the settings about Zoom, Slack and the like.
notice-app-settings = App Settings…
# Closes the alert.
notice-close = Close

## The last links in the menu

# A submenu with the last links.
recent-links = Recent Links
# An entry of it. $address: shortened. $place: where the link opened.
recent-opened = { $address } in { $place }
recent-dropped = { $address }, kept closed
recent-copied = { $address }, copied
recent-failed = { $address }, not opened
# The heading in the submenu of a link: what happened to it, and why.
# $rule, $service and $key as in the notices.
recent-opened-by-rule = Opened by the rule “{ $rule }”
recent-opened-by-service = Opened as a link of { $service }
recent-opened-by-key = Opened because { $key } was held
recent-opened-by-choice = Opened as you chose
recent-opened-by-sender = Opened as its sender asked
recent-dropped-by-rule = Kept closed by the rule “{ $rule }”
recent-copied-by-rule = Copied by the rule “{ $rule }”

## Another app has become the default browser

# Links of http or of https go to another app, and the others still come.
default-some-lost = Some links do not come to Viareto any more
default-lost = Viareto is no longer the default browser
# Opens the way to make Viareto the default browser.
default-make = Make Default…
# Viareto stays silent when this happens again.
default-do-not-warn = Do Not Warn Me

# Label of the action on the notice itself, when the desktop has one.
notice-show = Show
