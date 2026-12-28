### The menu of the icon in the menu bar, the notification area or the panel.
### The entries are short. "…" stands at the end when a window follows.

# Opens the way to make Viareto the browser that gets every link.
menu-become-default = Сделать Viareto браузером по умолчанию…
# Opens the messages about problems. $count (number): how many there are.
menu-messages = { $count ->
    [one] Показать { $count } сообщение…
    [few] Показать { $count } сообщения…
   *[other] Показать { $count } сообщений…
}
# Opens the links that nobody has answered yet. $count (number): how many.
menu-waiting = { $count ->
    [one] Показать { $count } ссылку в очереди…
    [few] Показать { $count } ссылки в очереди…
   *[other] Показать { $count } ссылок в очереди…
}
# Heading above the list of the browsers. The user picks the one for links
# without a rule.
menu-open-links-in = Где открывать ссылки
# An entry of that list: Viareto asks for each link.
menu-ask = Всегда спрашивать
# An entry of that list: the browser that runs at the moment.
menu-running = Запущенный браузер
# An entry of that list: the browser that was in front last.
menu-last-used = Последний браузер
# An entry of that list: the picker with a few browsers only.
menu-shortlist = Выбирать из короткого списка
# Starts a browser without a link. $browser: its name.
menu-start = Запустить { $browser }
# A submenu with the browsers, to start one without a link.
menu-start-browser = Запустить браузер
# Opens the link that the user has copied.
menu-open-copied = Открыть скопированную ссылку
# Opens the window with the links that were opened.
menu-history = История
# Opens the window that shows what Viareto does with each link.
menu-log = Журнал
# Opens the settings.
menu-settings = Настройки…
# Opens a page of the project in the browser.
menu-feedback = Отправить отзыв…
# Ends the application.
menu-quit = Завершить Viareto

## A browser for a while: the user has lent the links to another browser.

# Heading: which browser gets the links, until when, and how long that is.
# $browser: its name. $time: "18:00" or "Monday 09:00". $minutes (number).
menu-while = { $minutes ->
    [one] { $browser } до { $time }, осталась { $minutes } минута
    [few] { $browser } до { $time }, осталось { $minutes } минуты
   *[other] { $browser } до { $time }, осталось { $minutes } минут
}
# Adds time. $minutes (number): how much.
menu-while-more = { $minutes ->
    [one] Ещё на { $minutes } минуту
    [few] Ещё на { $minutes } минуты
   *[other] Ещё на { $minutes } минут
}
# The usual browser gets the links again at once.
menu-while-end = Завершить сейчас
# A submenu with "30 Minutes" and "2 Hours", and the browsers in each.
menu-for-a-while = На время
# An entry of that submenu. $minutes (number).
menu-while-minutes = { $minutes ->
    [one] На { $minutes } минуту
    [few] На { $minutes } минуты
   *[other] На { $minutes } минут
}
# An entry of that submenu. $hours (number).
menu-while-hours = { $hours ->
    [one] На { $hours } час
    [few] На { $hours } часа
   *[other] На { $hours } часов
}

## Modes, such as Work and Personal. Each has its own browsers.

# A submenu with the modes. $mode: the name of the one in force, by the user.
menu-mode = Режим «{ $mode }»
# Why this mode is in force. $time: "18:00" or "Monday 09:00". $next: the name
# of the mode after that.
menu-mode-chosen = Выбран вручную до { $time }, затем «{ $next }»
# As above, when the times of the modes decide.
menu-mode-schedule = По расписанию до { $time }, затем «{ $next }»
# As above, when no other mode follows.
menu-mode-schedule-only = По расписанию
# As above. A Focus is a state of macOS or Windows, such as Do Not Disturb.
menu-mode-focus = Пока включено фокусирование
# The times of the modes decide again.
menu-mode-follow = Следовать расписанию

## What a screen reader says about the icon, and its tooltip.

# $app is Viareto. $modes, $temporary and $lost are true or false. $mode is
# the current mode, $browser receives links until $time and $lost means
# another app has the links. $count (number) counts the ones still waiting.
menu-icon = { $app }{ $modes ->
    [true] , режим «{ $mode }»
   *[false] { "" }
    }{ $temporary ->
    [true] , { $browser } до { $time }
   *[false] { "" }
    }{ $lost ->
    [true] , не является браузером по умолчанию
   *[false] { "" }
    }{ $count ->
    [0] { "" }
    [one] , в очереди { $count } ссылка
    [few] , в очереди { $count } ссылки
   *[other] , в очереди { $count } ссылок
}

## Whoever looks after the computer has set something.

# Beside a setting that the user cannot change. $name: the organization.
managed-by = Под управлением { $name }.
