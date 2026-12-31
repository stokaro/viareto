### Browsers, senders and the destinations of links

## The profiles of a browser called $name

profiles-not-permitted = Нет доступа к профилям { $name }.
profiles-not-chosen = Viareto пока не может прочитать профили { $name }. Разрешить это можно в настройках на странице «Браузеры».
profiles-unreadable = Не удалось прочитать профили { $name }.
profiles-menu-unused = Профили { $name } доступны в меню браузера. Разрешить Viareto использовать его можно в настройках на странице «Браузеры».
profiles-menu-forbidden = Система не разрешает этой программе использовать меню { $name }.
profiles-menu-not-seen = Viareto читает профили из меню { $name }, пока браузер работает.
profiles-no-menu = Меню { $name } недоступно.
profiles-no-arguments = В этой версии нельзя выбрать профиль { $name }.
profiles-untested = { $name } — ещё не проверяли.
profiles-unknown = { $name } — профили не поддерживаются.

## A letter that selects a destination

letter-only = Введите одну букву.
# $letter is a single letter. $by is a browser or another destination.
letter-in-use = Буква { $letter } уже назначена для { $by }.

## The default browser. Keep http and https as written.

# Stands in for a browser whose name is unknown.
role-other = другое приложение
# $other is the other browser.
role-http = Viareto получает ссылки HTTP, а { $other } — ссылки HTTPS, которых большинство.
role-https = Viareto получает ссылки HTTPS, а { $other } — ссылки HTTP.
# $https and $http name two different browsers.
role-split = Браузер по умолчанию — { $https }, а ссылки HTTP получает { $http }. При нажатии ссылки не попадают в Viareto.
# $name is a browser name.
role-lost = Браузер по умолчанию — { $name }. При нажатии ссылки не попадают в Viareto.
role-unknown = Ссылки из других приложений пока не поступают в Viareto.

## Reasons that follow “because” in a log entry

reason-primary = ни одно правило не подошло и это основной браузер
# $key is a modifier key.
reason-alternative = нажата клавиша { $key }
reason-extension = ссылку отправило расширение браузера
# $name is the name of a rule.
reason-rule = подошло правило «{ $name }»
# $name is a service such as Zoom.
reason-service = это ссылка сервиса { $name }
reason-requested = так запросил отправитель
reason-chosen = вы выбрали этот вариант
# $from is a destination. $error can include the original system error.
reason-fallback = не удалось использовать { $from } ({ $error })

## Groups of browsers at the beginning of a sentence

group-running = Запущенный браузер
group-last = Последний использованный браузер
group-shortlist = Короткий список

## Why no browser in the group could open a link

group-not-running = ни один браузер из списка не был запущен
group-no-last = с момента запуска Viareto ни один браузер из списка не использовался
group-none = на этом компьютере нет ни одного браузера из списка

## Names of destinations within a sentence

# $name is a browser. $profile is one of its profiles.
name-profile = { $name } ({ $profile })
place-picker = окно выбора
place-nothing = ничего
place-clipboard = буфер обмена
place-absent = в этой системе назначение не задано
place-running = запущенный браузер
place-last = последний использованный браузер
place-shortlist = короткий список
place-unknown = назначение из более новой версии
# $name is a destination. The switches choose how to open it. $values lists the arguments for the browser.
place-options = { $name }{ $background ->
    [true] , в фоне
   *[false] { "" }
    }{ $window ->
    [true] , в новом окне
   *[false] { "" }
    }{ $app ->
    [true] , в окне приложения
   *[false] { "" }
    }{ $arguments ->
    [true] , с аргументами { $values }
   *[false] { "" }
}
# $name is an app. $workspace is one of its workspaces.
name-workspace = { $name } ({ $workspace })

## Reasons from the system or a script

port-no-settings = в системе нет такой настройки
port-no-folder = этой версии не нужно разрешение на доступ к папке
port-no-menu = здесь ни один браузер не предоставляет профили через меню
port-no-automations = в системе нет списка автоматизаций
port-no-run = в этой сборке нельзя запускать автоматизации
port-timeout = сервер не ответил вовремя
port-script-time = скрипт остановлен, так как превысил отведённое время
port-no-scripts = в этой сборке нельзя запускать скрипты
# $message comes from the script.
port-script-threw = ошибка скрипта — { $message }

## Why the name of a sender may be a guess

source-command = При нажатии ссылки в терминале система указывает сам терминал. Если ссылку открывает команда, Viareto может только предположить, откуда она пришла.
source-intermediary = Приложение открывает ссылки через другую программу. Именно её указывает macOS.
source-windows-settings = Windows не указывает, что ссылка открыта из параметров системы.
source-flatpak = Приложение работает в изолированной среде. Рабочий стол открывает его ссылки, не указывая отправителя.
source-snap = Приложение работает в изолированной среде. Служба snapd открывает его ссылки, не указывая отправителя.
source-plasma = Plasma сообщает названия только тех приложений, которые используют библиотеки GNOME, например Thunderbird. В остальных случаях Viareto считает вероятным отправителем активное приложение.
