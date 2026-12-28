### How and why a link opens

## Destinations within a sentence

place-handler = приложение для таких ссылок
# $name is a shortcut or a program.
place-automation = автоматизация «{ $name }»
place-nowhere = никуда

## The destination that a rule or the user asked for

# The link arrived earlier, so the state of the keys is unknown.
route-old = ссылка поступила раньше
# $name is a destination. $why explains the problem.
route-unusable = не удалось использовать { $name } ({ $why }). Ссылка откроется в основном браузере.
route-missing = приложение не установлено
# $name is the missing container of $browser.
route-no-container = В { $browser } нет контейнера «{ $name }». Ссылка откроется в { $browser } без контейнера.
# $name is the missing profile of $browser.
route-no-profile = В { $browser } нет профиля «{ $name }». Ссылка откроется в { $browser } без профиля.
route-no-private = этот браузер не может открыть ссылку в приватном окне
route-loop = это приложение перенаправляет ссылки, и ссылка вернулась бы обратно
route-workspace = вход в это рабочее пространство не выполнен
route-rule-only = это доступно только в правиле
route-absent = назначение для этой системы не задано
route-no-name = нет названия
route-unconfirmed = вы не подтвердили это в редакторе правил
route-depends = браузер определяется в момент открытия
route-newer = эта версия Viareto не поддерживает такой вариант

## What happened to the link

route-browser-list = список браузеров
route-command = Viareto не открывает собственные команды как ссылки
# The title of the window was not read.
route-no-rule = ни одно правило это не проверяет
# Reason for a change to the link. $destination is a browser or an app.
route-for = для { $destination }
# $count is the number of incorrect entries in the list.
route-host-lines = { $count ->
    [one] В списке сервисов сокращения ссылок { $count } строка не содержит имени узла
    [few] В списке сервисов сокращения ссылок { $count } строки не содержат имён узлов
   *[other] В списке сервисов сокращения ссылок { $count } строк не содержат имён узлов
}
# How a link was expanded. $host is a host name.
route-network = по сети, { $host }
# How a link was unwrapped. $services is a list of services.
route-offline = без сети, { $services }
# $kind is the key used in the rule file. $value is the text that matched.
route-matched = { $kind } { $value }

## Names of options in the log

option-arguments = аргументы запуска
option-title = заголовок окна
option-alternative = альтернативный браузер
option-script = скрипт
option-profile = профиль
option-skip-locked = пропуск окна выбора при заблокированном экране
option-background = фоновый режим
option-new-window = новое окно
option-app-window = окно приложения

## Why an option, rule or service was skipped

# When the organization has not given its name.
route-organization = ваша организация
# $by is the organization.
route-managed = { $by } это запрещает
route-own-link = ссылка поступила из того же приложения, куда её направляет правило
# Refers to launch arguments.
route-no-arguments = вы не подтвердили их в редакторе правил
route-off = пользователь отключил этот параметр
route-from-there = ссылка поступила оттуда же
route-unchanged = ссылку нужно открыть в исходном виде, это может сделать только браузер
# $name is a destination.
route-from = ссылка поступила из { $name }
route-locked = экран заблокирован
# $name is a destination.
route-unsupported = { $name } не поддерживает эту возможность

## When a browser cannot start or a link cannot open. $error can include a message from the system.

route-list-error = Не удалось получить список браузеров ({ $error })
route-nobody = никто не отправлял ссылку
route-no-browser = На компьютере нет браузеров.
# $name is a destination.
route-no-start = Не удалось запустить { $name } ({ $error })
route-not-picker = окно выбора не может быть назначением
# Refers to the picker.
route-no-picker = окно выбора недоступно
# $link is a single address.
route-lost-link = Не удалось открыть { $link } ({ $error })
# $count is at least two.
route-lost-many = { $count ->
    [one] Не удалось открыть { $count } ссылку ({ $error })
    [few] Не удалось открыть { $count } ссылки ({ $error })
   *[other] Не удалось открыть { $count } ссылок ({ $error })
}
route-none-installed = на компьютере нет браузеров
# $name is a destination.
route-failure = Не удалось использовать { $name } ({ $error }).
# $problem is the preceding sentence.
route-instead = { $problem } Вместо этого ссылка откроется в { $destination }.
# Two reasons after “because”. $reason explains the destination and $picked explains the choice within it.
route-because = { $reason }, и { $picked }

## Choosing between several browsers. Reasons after “because”.

picked-running = браузер уже был запущен
picked-last = этим браузером пользовались последним
picked-only = на компьютере нет других браузеров из списка
# $count is the number of browsers to choose from.
picked-ask = { $count ->
    [one] на компьютере есть { $count } браузер из списка
    [few] на компьютере есть { $count } браузера из списка
   *[other] на компьютере есть { $count } браузеров из списка
}
# $name is a destination.
picked-no-stand-in = { $name } не может его заменить
picked-empty = нет ни одного браузера
# $case describes when to use a fallback. $problem says why it failed.
picked-case = Если { $case }, то { $problem }.
# $because and $why are two reasons.
picked-neither = { $because }, и { $why }
# $because is why no browser applied. $why is why the fallback $name failed.
picked-failed = { $because }, а { $name } недоступен ({ $why })
# Refers to the sender of a link.
picked-no-source = это не имеет значения
