### Notices of the system, and the alerts and menu entries with the same
### content. A title is one line.

## The title for one link

# $place: the name of a browser, a profile or an app.
notice-opened = Открыто в { $place }
# The place that was wanted did not work. $place: where the link opened.
notice-opened-instead = Вместо этого открыто в { $place }
# The rule says that such links do not open.
notice-dropped = По правилу ссылка не открылась
# The rule says that such links are copied.
notice-copied = Правило скопировало ссылку
# Nothing took the link.
notice-failed = Не удалось открыть ссылку

## The title for several links of the same moment. Every $count, $all and
## $failed is a number.

# Each of them.
notice-all-dropped = { $count ->
    [one] По правилам не открыта { $count } ссылка
    [few] По правилам не открыты { $count } ссылки
   *[other] По правилам не открыто { $count } ссылок
}
# Each of them.
notice-all-copied = { $count ->
    [one] По правилам скопирована { $count } ссылка
    [few] По правилам скопированы { $count } ссылки
   *[other] По правилам скопировано { $count } ссылок
}
# All in the same place. $place: the name of a browser, a profile or an app.
notice-all-in-one = { $count ->
    [one] В { $place } открыта { $count } ссылка
    [few] В { $place } открыты { $count } ссылки
   *[other] В { $place } открыто { $count } ссылок
}
# In several places.
notice-all-opened = { $count ->
    [one] Открыта { $count } ссылка
    [few] Открыты { $count } ссылки
   *[other] Открыто { $count } ссылок
}
# The others were copied or kept closed by a rule.
notice-some-opened = Открыто ссылок — { $count } из { $all }
# $failed: how many of $all did not go where a rule or the user wanted.
notice-some-failed = Не удалось открыть в нужном месте — { $failed } из { $all }
# None went where it should.
notice-all-failed = { $all ->
    [one] Не удалось открыть { $all } ссылку в нужном месте
    [few] Не удалось открыть { $all } ссылки в нужном месте
   *[other] Не удалось открыть { $all } ссылок в нужном месте
}

## The text of the notice. Sentences follow each other with a space.

# $address: a host or a whole address. $rule: the name of the rule that chose
# the place, by the user.
notice-by-rule = { $address } — по правилу «{ $rule }».
# A service is Zoom, Slack and the like. $service: its name.
notice-by-service = { $address } — ссылка сервиса { $service }.
# The user held a key with the click. $key: its name, such as Shift.
notice-by-key = { $address } — при нажатой клавише { $key }.
# The user chose the place in the picker.
notice-by-choice = { $address } — по вашему выбору.
# The program that sent the link named the place.
notice-by-sender = { $address } — по запросу отправителя.
# One browser of several was taken. $picked: why this one, such as "it was
# running".
notice-by-picked = { $address } — { $picked }.
# The rule named several browsers. $picked as above.
notice-by-rule-picked = { $address } — по правилу «{ $rule }», так как { $picked }.
notice-by-service-picked = { $address } — ссылка сервиса { $service }. Выбран этот браузер, так как { $picked }.
notice-by-key-picked = { $address } — клавиша { $key } была нажата и { $picked }.
notice-by-choice-picked = { $address } — по вашему выбору, так как { $picked }.
notice-by-sender-picked = { $address } — по запросу отправителя, так как { $picked }.
# Several links. $count (number): how many a rule has copied.
notice-count-copied = Скопировано ссылок — { $count }.
# $count (number): how many a rule has kept closed.
notice-count-dropped = Пропущено по правилу — { $count }.
# $places: a list of the next message, with commas between.
notice-places = Открыто — { $places }.
# $count (number): how many links opened in $place.
notice-place = { $count } в { $place }
# Between the parts of a list.
notice-list-comma = ,{" "}
# The user can open it in another browser as well.
notice-stays-one = Если открыть ссылку ещё где-нибудь, здесь она останется открытой.
notice-stays-many = Если открыть ссылки ещё где-нибудь, здесь они останутся открытыми.

## The buttons

# Shows the picker for the same links again.
notice-elsewhere = Открыть в другом месте…
# Opens the rule that chose the place.
notice-edit-rule = Изменить правило…
# Opens the list of the rules, because several chose.
notice-show-rules = Показать правила…
# Opens the page of the settings about Zoom, Slack and the like.
notice-app-settings = Настройки приложений…
# Closes the alert.
notice-close = Закрыть

## The last links in the menu

# A submenu with the last links.
recent-links = Недавние ссылки
# An entry of it. $address: shortened. $place: where the link opened.
recent-opened = { $address } в { $place }
recent-dropped = { $address } — пропущено
recent-copied = { $address } — скопировано
recent-failed = { $address } — не открыто
# The heading in the submenu of a link: what happened to it, and why.
# $rule, $service and $key as in the notices.
recent-opened-by-rule = Открыто по правилу «{ $rule }»
recent-opened-by-service = Открыто как ссылка сервиса { $service }
recent-opened-by-key = Открыто при нажатой клавише { $key }
recent-opened-by-choice = Открыто по вашему выбору
recent-opened-by-sender = Открыто по запросу отправителя
recent-dropped-by-rule = Пропущено по правилу «{ $rule }»
recent-copied-by-rule = Скопировано по правилу «{ $rule }»

## Another app has become the default browser

# Links of http or of https go to another app, and the others still come.
default-some-lost = Часть ссылок больше не поступает в Viareto
default-lost = Viareto больше не является браузером по умолчанию
# Opens the way to make Viareto the default browser.
default-make = Сделать браузером по умолчанию…
# Viareto stays silent when this happens again.
default-do-not-warn = Больше не предупреждать

# Label of the action on the notice itself, when the desktop has one.
notice-show = Показать
