## The editor for a script
# The title of the window.
script-title = Скрипт для всех ссылок
# The title of the window.
script-title-rule = Скрипт правила
# Takes the script over into the rule.
script-use = Использовать скрипт
# Below the field with the script.
script-when = Выполняется для каждой ссылки до проверки правил.
# Below the field with the script.
script-when-rule = Выполняется, когда срабатывает правило. Откроется ссылка, которую вернёт скрипт.
# The label of a button that opens a page.
help = Справка
# Opens a page of the project in the browser.
script-help = Возможности скриптов
# A field. The script is tried with this link.
script-sample = Тестовая ссылка
# The field is empty.
script-sample-missing = Введите ссылку для проверки скрипта.
# The label of some buttons, for a screen reader.
actions = Действия
# Tries the script. Nothing opens.
script-run = Выполнить
# Copies the link that the script leaves.
script-copy = Скопировать результат
# Opens the link that the script leaves.
script-open = Открыть результат
# The script has changed since then.
script-result-old = Предыдущий результат
# What the script writes with console.log().
script-console-title = Консоль
# $app: its name.
script-sample-source = При проверке источником ссылки считается { $app }.
# undefined is a word of JavaScript.
script-sample-no-source = При проверке источник неизвестен, поэтому значение $.sourceApp — undefined.
# There is no result yet.
script-result-none = Выполните скрипт, чтобы увидеть полученную ссылку.
# The script has written nothing.
script-console-none = Нет вывода
# A question when the window closes.
script-save = Сохранить изменения в скрипте?
# A question when the window closes.
script-use-changed = Использовать изменённый скрипт?
# The rule keeps the script from before.
script-use-not = Не использовать
# Below that question.
script-lost = Иначе изменения будут потеряны.
# The title of a message. The reason follows.
script-not-saved = Скрипт не сохранён

## The page Shortcuts
# Other words that find the rows.
shortcuts-search = клавиатура, горячая клавиша, глобальные, буфер обмена
# What the keys do.
shortcut-menu = Открыть меню
# What the keys do.
shortcut-copied = Открыть скопированную ссылку
# What the keys do, below "Open the copied link".
shortcut-copied-alternative = Открыть её в альтернативном браузере
# What the keys do.
shortcut-next-mode = Перейти к следующему режиму
# The user has pressed a key alone.
shortcut-bare-macos = Вместе с клавишей удерживайте Control, Option или Command.
# The user has pressed a key alone.
shortcut-bare = Вместе с клавишей удерживайте Ctrl, Alt или Shift.
# These keys write a letter.
shortcut-types-macos = Удерживайте также Control или Command. Option и Shift нужны для ввода текста.
# These keys write a letter.
shortcut-types = Удерживайте также Ctrl или Alt. Shift нужен для ввода текста.
# These keys belong to the app in front.
shortcut-apps-macos = Сочетания Command с одной клавишей нужны самим приложениям. Удерживайте ещё одну клавишу.
# These keys belong to the app in front.
shortcut-apps = Сочетания Ctrl или Alt с одной клавишей нужны самим приложениям. Удерживайте ещё одну клавишу.
shortcut-kept-macos = Это сочетание зарезервировано macOS.
shortcut-kept-windows = Это сочетание зарезервировано Windows.
shortcut-kept-linux = Это сочетание зарезервировано системой.
# The page of the system's settings is named as macOS does.
shortcut-system-macos = Сочетание занято командой macOS. См. раздел «Клавиатура» системных настроек.
shortcut-system = Сочетание занято системной командой.
shortcut-taken = Сочетание уже занято другим приложением. Система не сообщает, каким именно.
# $why: the reason, as a part of a sentence.
shortcut-failed = Система не приняла сочетание клавиш ({ $why }).
# Why the system cannot listen for the shortcut.
shortcut-no-key = Сочетание не принято. На клавиатуре нет такой клавиши.
shortcut-no-code = Сочетание не принято. Для этой клавиши в macOS нет кода.
shortcut-no-x = Сочетание не принято. Нет подключения к X-серверу.
# $status is the error code from macOS, with its sign.
shortcut-status = Система не приняла сочетание клавиш (ошибка { $status }).
# What the keys do, in the middle of a sentence.
shortcut-copied-alternative-full = Открыть скопированную ссылку в альтернативном браузере
# A reason, as a part of a sentence.
shortcut-waits = рабочая среда ещё не ответила
# $command: what the keys do.
shortcut-own = Это сочетание уже назначено команде «{ $command }».
# $command: what the keys do. $why: a sentence.
shortcut-broken = Не работает сочетание клавиш для команды «{ $command }». { $why }
# The empty field. The user presses it and then the keys.
shortcut-record = Записать сочетание
# The field waits for the keys.
shortcut-recording = Нажмите клавиши
# A sign in the field, for a screen reader.
shortcut-clear = Удалить сочетание
# Below the fields.
shortcuts-note-windows = Эти сочетания работают во всех приложениях. При смене раскладки сочетание следует за буквой.
# Below the fields.
shortcuts-note-linux = Эти сочетания работают во всех приложениях. При смене раскладки клавиши остаются на прежних местах.
# $why: the reason, as a part of a sentence.
shortcut-desktop-failed = Рабочая среда не назначила сочетание клавиш ({ $why }).
# $why: the reason, as a part of a sentence.
shortcuts-not-here = Viareto может использовать сочетания клавиш во всех приложениях. Здесь это невозможно, так как { $why }.
# The command has no keys.
shortcut-none = Не задано
# Opens a dialog of the desktop.
shortcut-choose = Выбрать клавиши…
# Opens a dialog of the desktop.
shortcut-change = Изменить клавиши…
# Below the list.
shortcuts-note-desktop-asks = Эти сочетания работают во всех приложениях. Рабочая среда предложит выбрать клавиши в отдельном окне.
# Below the list.
shortcuts-note-desktop = Эти сочетания работают во всех приложениях. Их назначает рабочая среда. Изменить сочетания можно в её настройках клавиатуры.
# The label of the button.
shortcut-keys = Клавиши

## The page Apps
# A title.
services-installed = Установленные приложения
# Below the services.
services-installed-note = Ссылки на встречи, чаты, документы и другие материалы открываются в приложении сервиса. Ваши правила могут иметь приоритет.
# A title.
services-without = Сервисы без приложения
# Below the services.
services-without-note = Viareto не знает настольных приложений для ссылок этих сервисов. Вы можете сами выбрать, где их открывать.
# A title.
services-missing = Неустановленные приложения
# Below the services.
services-missing-note = До установки приложения ссылки на этот сервис открываются как обычно.
# Below a service.
service-signed-out = В приложении не выполнен вход ни в одно рабочее пространство. Ссылки открываются в браузере.
# A choice: the rules and the primary browser decide.
service-off = Как любую другую ссылку
# Below a service.
service-some = Приложение может открывать только часть ссылок. Остальные откроются в браузере.

## Settings for several computers, on the page Advanced
# A button.
folder-take-and-add = Использовать и добавить мои правила
# A button.
folder-take = Использовать
# A question.
folder-found = Использовать настройки из этой папки?
# The title of a panel that chooses a folder.
folder-choose-title = Выберите папку с настройками для ваших компьютеров.
# The button of that panel.
folder-choose-now = Использовать эту папку
# Opens that panel.
folder-choose = Выбрать папку…
# The label of the row.
folder = Настройки для нескольких компьютеров
# Below the button. The names are programs that copy files between computers.
folder-help = Сохраните настройки в папке, которую синхронизирует iCloud Drive, Dropbox, Syncthing или Git. Само приложение Viareto ничего не отправляет.
# The settings are only on this computer again.
folder-leave = Перестать использовать папку

## The history
# The head of a column.
column-time = Время
# The head of a column.
column-link = Ссылка
# The head of a column: the app that the link comes from.
column-from = Источник
# The head of a column: the browser or app.
column-opened-in = Где открыто
# The title of the window.
history-title = История
# The name of the table, for a screen reader.
history-list = Открытые ссылки
# The table is empty.
history-none = Ссылок пока нет.
# The search has found nothing.
history-none-found = Ссылок с таким текстом нет.
# Asks before it removes all links.
history-clear = Очистить историю…
# A button and an entry in a menu.
copy-link = Скопировать ссылку
# Opens the selected links once more.
history-again = Открыть снова
# Below a question.
no-undo = Отменить это действие нельзя.
# The button that removes all links.
history-clear-now = Очистить историю
# The label of a text.
history-off = Viareto не сохраняет открытые ссылки
# Switches the history on.
history-keep = Сохранять ссылки
# The empty field of a search, and its name.
search = Поиск
# A submenu with browsers.
open-in = Открыть в
# An entry in the menu of a line.
history-remove = Удалить из истории

## The log
# A choice: which lines are shown.
log-all = Всё
# A choice.
log-received = Полученные ссылки
# A choice.
log-changed = Изменения ссылки
# A choice.
log-console = Вывод скриптов
# A choice.
log-decided = Правила и решения
# Filters the log to actions such as opening a link.
log-opened = Открытые ссылки
# A choice.
log-problems = Проблемы
# The title of the window.
log-title = Журнал
# The name of the table, for a screen reader.
log-list = Что произошло с каждой ссылкой
# The label of the choice.
log-show = Показать
# The head of a column.
column-event = Событие
# The head of a column.
column-details = Подробности
# The table is empty.
log-none = Нажмите ссылку в другом приложении, чтобы увидеть, что с ней произойдёт.
# The choice leaves nothing.
log-none-kind = Таких событий пока не было.
# Empties the table.
log-clear = Очистить
# Copies the lines.
log-copy = Скопировать как текст
# The label of a text.
log-note = Журнал ведётся, только пока открыто это окно

## The events in the log. Each is a few words, as the head of a line.
event-received = Получено
# A mode is a set of browsers and rules, such as Work.
event-mode = Режим
event-protected = Сохранена исходная ссылка
# The details for the event before. A redirect page is the one of a mail
# protection service.
event-protected-text = Правила проверили конечный адрес, а браузер получит страницу перенаправления.
event-rule = Правило сработало
event-rule-skipped = Правило пропущено
# A service is Zoom, Slack and the like.
event-service = Сервис найден
event-service-skipped = Сервис пропущен
event-option = Параметр пропущен
# One browser of a list was taken.
event-picked = Выбран один из нескольких
event-stays-closed = Не открывать
event-is-copied = Скопировать
event-goes-to = Назначение
event-asked = Показано окно выбора
event-opened = Открыто
event-stayed = Оставлено в той же вкладке
event-ran = Автоматизация завершена
event-dropped = Пропущено по правилу
event-copied = Скопировано
event-failed = Нельзя использовать
event-not-opened = Не удалось открыть
# A step that did not work, as a column entry. Unwrap: take a link out of a
# redirect page.
event-no-unwrap = Адрес не извлечён
# Expand: follow a shortened link.
event-no-expand = Ссылка не раскрыта
# Clean: remove tracking parameters.
event-no-clean = Параметры не удалены
event-no-script = Скрипт пропущен
event-no-rule-script = Скрипт правила пропущен
event-no-rules = Правила пропущены
event-no-https = Без перехода на HTTPS
event-no-edit = Без изменений
event-no-open = Не открыто

## The page Diagnostics
# The title while Viareto looks.
checks-looking = Идёт проверка…
# The title after that.
checks-fine = Проблем не обнаружено
# Below the title.
checks-text = Viareto проверит весь путь ссылки. Настройки не изменятся, браузер не откроется.
# A button.
checks-again = Проверить ещё раз
# Other words that find the row.
checks-search = диагностика, проблема, помощь, проверка
# The title above the checks without a problem.
checks-others = Другие проверки
# A button.
test-link = Отправить тестовую ссылку
# Beside the button.
test-link-text = Viareto откроет ссылку так же, как другие приложения, и сообщит, дошла ли она. Браузер не откроется.
# After the button was pressed.
test-link-waits = Ожидание ссылки…
# Other words that find the row.
test-link-search = попробовать, получить, поступить
# Other words that find the row with a command.
command-search = терминал
# A button that repairs a problem.
fix-login = Запускать при входе
# A button that opens the page Browsers.
fix-browser = Выбрать браузер…
# A button that opens the page Browsers, to allow access to profiles there.
fix-browsers = Показать браузеры
# A button that opens the page Rules.
fix-rules = Показать правила
# A button that opens the options for copied links.
fix-options = Показать параметры

## The picker, which asks where a link opens
# A message instead of the picker.
picker-nothing = Выбирать не из чего. Браузеры не найдены.
# A reason, as a part of a sentence.
picker-deleted = все данные удалены
# $error: from the system.
waiting-not-written = Не удалось сохранить очередь ссылок ({ $error })
# $host: a site such as example.com. $error: from the system.
site-rule-failed = Не удалось сохранить правило для { $host } ({ $error })
# A notice. $host: a site. $place: a browser, a profile or an app.
site-rule-new = Новое правило открывает ссылки на { $host } в { $place }.
# A notice, as above.
site-rule-changed = Теперь правило открывает ссылки на { $host } в { $place }.
# A notice, as above.
site-rule-same = Ссылки на { $host } уже открываются в { $place } по правилу.

## Changing a link in the picker
# The field for the changed link is empty.
link-missing = Введите ссылку
# The field has something else.
link-wrong = Это не ссылка
# $scheme: such as ftp.
link-scheme = Viareto не открывает ссылки со схемой { $scheme }:
# The field has a link that begins with viareto:.
link-command = Это команда Viareto, а не ссылка
# A sign beside the link: it begins with http.
link-http = Без шифрования
# A sign beside the link: a page in a file.
link-file = На этом компьютере
# A sign beside the link.
link-other = Не веб-страница
# The second line of an entry.
private-window = Приватное окно
# An entry in the menu of a browser.
picker-new-window = Открыть в новом окне
# An entry in the menu of a browser.
picker-private = Открыть в приватном окне
# An entry in the menu of a browser. $host: a site.
picker-rule-same = Для { $host } уже есть такое правило
# An entry in the menu of a browser that makes a rule. $host: a site.
picker-rule = Всегда открывать { $host } здесь
# The title of the picker. $host: a site.
picker-question-host = Выберите браузер для { $host }
# In a line about a link, after its app and its time.
link-http-phrase = без шифрования
# In a line about a link. $place: where it is open already.
link-open-in = открыть в { $place }
# Opens a window with a destination for each link.
picker-each = Выбрать для каждой…
# The search has found nothing.
picker-found-none = Ничего не найдено
# $left and $all are numbers.
picker-found = Найдено { $left } из { $all }
# Below the button that makes a rule.
picker-rule-asks = Правило предписывает спрашивать каждый раз
# Below the button that makes a rule. $browser: its name.
picker-rule-opens = Правило открывает ссылку в { $browser }
# No link of the list has a check mark.
picker-check = Отметьте ссылки, которые нужно открыть
# $count and $all are numbers.
picker-opens-some = Откроется ссылок — { $count } из { $all }
# $place: where the link is open already.
picker-stays = Ссылка останется открытой и в { $place }
# $browser: its name. "Here" is the site of the link.
picker-last = В прошлый раз вы выбрали здесь { $browser }
# What a held key does.
picker-background = Откроется в фоне
# What a held key does. $host: a site.
picker-always = Всегда открывать { $host } там
# Discard the current edit and return to the last accepted address.
picker-undo = Отменить изменения
# Keep the edited address in the picker without opening it.
picker-apply = Применить изменения
# A field with the link opens.
picker-edit = Изменить ссылку
# A button that is off.
picker-code-long = Слишком длинная ссылка для QR-кода
# A button.
picker-code = Показать QR-код
# A button.
copy-links = Скопировать ссылки
# Opens the share menu of the system.
share = Поделиться…
# The name of the field that searches.
picker-search = Найти браузер
# A check mark. $host: a site.
picker-remember = Запомнить мой выбор для { $host }
# $name: a browser.
name-private = { $name } (приватное окно)

## The question when Viareto is removed from Windows
leave-title = Удалить и ваши настройки?
# A button.
leave-settings = Оставить настройки

## The language and the objects of a script, below its field. JavaScript and
## the words with $ and . stay as they are.

script-language = Язык скрипта — JavaScript.
script-url = В $.url находится ссылка. Измените её, например с помощью $.url.hostname = 'example.org', или присвойте $.url другую ссылку.
script-source = Если Viareto известно приложение-источник, в $.sourceApp будут его идентификатор и название.
script-console = Вызов console.log() выводит строку внизу.
# Follows the reason why the script has failed.
script-failed = Ссылка останется без изменений.
# The last line of a long output. $count (number): lines without room.
script-more-lines = { $count ->
    [one] … и ещё { $count } строка
    [few] … и ещё { $count } строки
   *[other] … и ещё { $count } строк
}

## The folder with the settings for several computers. $folder: its path.
## $why: the reason, as a part of a sentence.

folder-search = синхронизация, общий доступ, облако, icloud, dropbox, syncthing, git, dotfiles, резервная копия, компьютеры
# $count (number): the rules in the folder.
folder-has = { $count ->
    [0] В папке { $folder } есть настройки без правил.
    [one] В папке { $folder } есть настройки и { $count } правило.
    [few] В папке { $folder } есть настройки и { $count } правила.
   *[other] В папке { $folder } есть настройки и { $count } правил.
    } Они заменят настройки на этом компьютере. Viareto сохранит копию ваших настроек.
folder-in-use = Ваши настройки и правила находятся в папке { $folder }.
folder-trouble = Настройки из папки { $folder } сейчас недоступны ({ $why }). Viareto продолжает использовать последнюю доступную копию. Ваши изменения пока остаются на этом компьютере.
folder-trouble-now = Настройки из папки недоступны ({ $why }). Viareto продолжает использовать последнюю доступную копию. Ваши изменения пока остаются на этом компьютере.
# A reason.
folder-silent = нет ответа
# $file: the name of the copy.
folder-kept = Прежние настройки сохранены в файле { $file }.
# The title of a message. The reason follows.
folder-not-used = Не удалось использовать папку

## The workspaces of a service such as Slack, on the page Apps

# $workspaces: names with commas between.
service-workspaces = Выполнен вход в { $workspaces }. Ссылки других рабочих пространств откроются в браузере.
# $why: the reason, as a part of a sentence.
service-workspaces-unknown = Ссылки с названием рабочего пространства открываются в браузере, так как { $why }.

## The history

# $count (number): how many links it holds at most.
history-off-text = { $count ->
    [one] В истории хранится последняя { $count } ссылка.
    [few] В истории хранятся последние { $count } ссылки.
   *[other] В истории хранятся последние { $count } ссылок.
    } История остаётся на этом компьютере.
# Follows the text above.
history-off-before = Ниже показаны ссылки, сохранённые ранее.
# A line, for a screen reader. $browser: where the link was opened. $time: when.
history-line = { $link }, открыто в { $browser } в { $time }
# The same when the app is known that the link came from.
history-line-from = { $link } из { $app }, открыто в { $browser } в { $time }
# $count (number): how many links there are.
history-clear-title = { $count ->
    [1] Удалить ссылку из истории?
    [one] Удалить все ссылки из истории ({ $count })?
    [few] Удалить все { $count } ссылки из истории?
   *[other] Удалить все { $count } ссылок из истории?
}

## The details of a line in the log. $reason and $why: the reason, as a part
## of a sentence.

# $count (number): how many lines it holds at most.
log-note-text = { $count ->
    [one] Журнал хранит { $count } последнюю строку.
    [few] Журнал хранит { $count } последние строки.
   *[other] Журнал хранит { $count } последних строк.
    } В файл ничего не записывается.
# $mode: the name of the mode, and why it is in force.
log-mode-chosen = { $mode }, по вашему выбору
log-mode-schedule = { $mode }, по расписанию
log-mode-focus = { $mode }, пока включено фокусирование
# $rule: its name. $value: what fitted. $organization: who manages the rule.
log-rule-by = { $rule }, совпадение — { $value }
log-rule-managed = { $rule } (под управлением { $organization })
log-rule-by-managed = { $rule }, совпадение — { $value } (под управлением { $organization })
# $from: such as "The running browser". $name: the browser that was taken.
log-picked = { $from } — { $name }, так как { $why }
log-because = так как { $reason }
# $place: the browser, with options such as ", in the background".
log-goes-to = { $place }, так как { $reason }
# $name: the automation.
log-ran-fine = { $name }, без ошибок

## How a link came. $way is one of the first twelve, $app the name of an app.

log-way-click = Нажатие ссылки
log-way-file = Открытие файла
log-way-handoff = Передано с другого устройства
log-way-airdrop = Получено по AirDrop
log-way-share = Через меню «Поделиться»
log-way-services = Через меню «Службы»
log-way-clipboard = Из буфера обмена
log-way-extension = Из расширения браузера
log-way-page = Нажатие ссылки на странице
log-way-scheme = Через ссылку viareto:
log-way-automation = Из автоматизации
log-way-command = Из командной строки
log-from = { $way } в { $app }
log-from-likely = { $way }, вероятно, в { $app }
log-from-unknown = { $way }. Приложение неизвестно ({ $why })

## Numbers in the diagnostics and the picker. $count is a number.

checks-found = { $count ->
    [one] Найдена { $count } проблема
    [few] Найдены { $count } проблемы
   *[other] Найдено { $count } проблем
}
# The title of the picker when no site is named.
picker-question = { $count ->
    [1] Выберите браузер для ссылки
    [one] Выберите браузер для { $count } ссылки
   *[other] Выберите браузер для { $count } ссылок
}
picker-opens-all = { $count ->
    [1] Откроет ссылку
    [one] Откроет все ссылки ({ $count })
    [few] Откроет все { $count } ссылки
   *[other] Откроет все { $count } ссылок
}
# Other links wait as well.
picker-more-in-menu = { $count ->
    [one] Ещё { $count } ссылка в меню
    [few] Ещё { $count } ссылки в меню
   *[other] Ещё { $count } ссылок в меню
}
# In a line about a link: how often it came.
picker-times = { $count ->
    [few] { $count } раза
   *[other] { $count } раз
}
links-count = { $count ->
    [one] { $count } ссылка
    [few] { $count } ссылки
   *[other] { $count } ссылок
}
links-waiting = { $count ->
    [one] В очереди { $count } ссылка
    [few] В очереди { $count } ссылки
   *[other] В очереди { $count } ссылок
}
# In the picker while the keyboard is in another window.
picker-quiet = Нажмите здесь, чтобы использовать клавиатуру
# For a screen reader. $first: the entry that Return opens. $all is a number.
picker-choose-return = Вариантов — { $all }. Нажмите Return, чтобы открыть { $first }
picker-found-return = Найдено { $count } из { $all }. Нажмите Return, чтобы открыть { $first }
# What the user has typed is no whole link.
link-start = Начните с https://

## Viareto is being removed from Windows. The sentences follow each other.

leave-going = Идёт удаление Viareto.
leave-windows = При следующем нажатии ссылки Windows предложит выбрать браузер.
# $browsers: the names of one or two browsers.
leave-windows-before = При следующем нажатии ссылки Windows предложит выбрать браузер. До установки Viareto — { $browsers }.
leave-keep = Можно оставить настройки, правила и историю на случай повторной установки.

## Messages in the menu and in alerts. $error and $why come from the system or
## are a part of a sentence.
# The title of a message. The reason follows.
rules-not-exported = Правила не экспортированы
# After a crash. "Show Report…" is report-show, "Send Feedback" is feedback,
# and Advanced is page-advanced.
crash-told = В прошлый раз в Viareto произошла ошибка. Возможно, приложение завершило работу. Откройте страницу «Дополнительно» в настройках и нажмите «Показать отчёт…». Вы можете прислать сведения об ошибке через «Отправить отзыв». Автоматически ничего не отправляется.
settings-not-saved = Не удалось сохранить настройки ({ $error })
# The title of a message with several texts.
messages-title = Сообщения Viareto
# When there is no window, $title and $problem share a single line.
message-detail = { $title } — { $problem }
# macOS only: the user has sent a text from another app.
service-no-link = В выделенном тексте нет ссылки.
# The keys that work in every app.
shortcuts-broken = Не работают сочетания клавиш ({ $why })
# The title of a message. The reason follows.
rules-not-imported = Правила не импортированы
history-not-written = Не удалось записать историю ({ $error })
# The title of a message. The reason follows.
history-not-read = Не удалось прочитать историю
# $problem: from the system.
login-not-changed = Система не изменила настройку запуска при входе ({ $problem })
# $command: for a terminal.
default-run-command = Чтобы сделать Viareto браузером по умолчанию, выполните команду { $command }
# $problem: the reason.
default-not-now = Viareto не выбран браузером по умолчанию ({ $problem })
# The title of a message. The reason follows.
give-back-failed = Не удалось вернуть ссылки браузеру
# A reason why the app is not known, as a part of a sentence: it is a link of
# Viareto.
sender-self = само приложение Viareto

## Clipboard and app settings. $error comes from the system.
clipboard-no-link = В буфере обмена нет ссылки.
# A reason why the app is not known, as a part of a sentence.
sender-clipboard = ссылка поступила из буфера обмена
link-not-copied = Не удалось скопировать ссылку ({ $error })
system-settings-failed = Не удалось открыть системные настройки ({ $error })
system-did-not-ask = Система не показала запрос ({ $error })
did-not-work = Не удалось выполнить действие ({ $error }).
# "It" is an app that the user has chosen for a rule.
app-is-helper = Ссылки от этого приложения будут приходить от имени другого приложения или без указания источника.
app-takes-no-links = Выбранное приложение не принимает ссылки.
browsers-not-listed = Не удалось получить список браузеров ({ $error })

## Errors while opening a link or working with files. $error comes from the system.
# A part of Viareto has stopped while it opened a link.
crash-now = В Viareto произошла ошибка. Возможно, ссылка не открылась.
# $why: the reason, as a part of a sentence.
own-link-refused = Команда из ссылки viareto: не выполнена ({ $why }).
# $name: a browser or an app.
app-not-started = Не удалось запустить { $name } ({ $error })
# $file: a path.
file-not-written = Не удалось записать { $file } ({ $error }).
# $file: the name of a file, or of two with list-and between them.
file-not-read = Не удалось прочитать { $file } ({ $error }).
# The links stay in the history. The title of a message.
history-not-cleared = Ссылки не удалены
# For a screen reader, after a line of a list has moved. $line: its text.
# $place and $count are numbers.
line-moved = { $line }, позиция { $place } из { $count }

## The history, log and shortcuts

# Width samples for the time, source and destination columns, never shown.
# Use a realistic time, app name and browser with a profile.
history-time-width = 22:00
history-source-width = Microsoft Outlook
history-browser-width = Google Chrome, Работа
# The previous address of a link. $how explains the change.
log-before = До изменения — { $before }
log-how-before = { $how }. До изменения — { $before }
# $name is a rule, option, app or service. $why comes from the program or system.
log-reason = { $name } — { $why }
# Headings for successful steps of link processing.
event-unwrapped = Адрес извлечён
event-expanded = Короткая ссылка раскрыта
event-cleaned = Параметры удалены
event-script = Изменено скриптом
event-rule-script = Изменено скриптом правила
event-https = Переход на HTTPS
event-edit = Вы изменили ссылку в окне выбора
event-changed = Изменено
# Follows the reason for rejecting a new shortcut.
shortcut-previous = Старое сочетание клавиш продолжает работать.
# Reason for an unknown source in the log.
sender-no-process = процесс не проверялся
