### Messages from the Linux desktop

## Starting a program

# $name is a program name.
linux-no-program = программа { $name } не найдена
linux-no-command = в файле .desktop нет команды

## Information from the desktop

linux-keys = Wayland не сообщает приложению, какие клавиши нажаты
linux-no-x = нет доступного X-сервера
linux-session-unknown = диспетчеру входа неизвестен этот сеанс
linux-no-focus = рабочая среда не поддерживает сеансы фокусировки

## The sender of a link, its window and its title

linux-source-sandbox = приложение изолировано, и рабочая среда не сообщает его название
linux-source-unnamed = рабочая среда не сообщает, какое приложение открыло ссылку
linux-source-not-app = программа, отправившая ссылку, не относится ни к одному из установленных приложений
linux-no-title = у окна нет заголовка
linux-wrong-app = активно окно другого приложения
linux-front-unnamed = рабочая среда не указала активное окно
linux-front-unknown = эта рабочая среда не сообщает программам, какое окно активно
# $group is a systemd group name.
linux-source-service = ссылку отправила программа без окна ({ $group })

## Position of the picker

linux-no-compositor = композитор Wayland не отвечает
linux-no-display = в этом сеансе нет дисплея
linux-ended = работа графической среды завершена

## Reading the active window on KDE Plasma

linux-bus-name = шина не присвоила имя
linux-kwin-script = KWin не запустил скрипт

## When the desktop asks for permission. $why comes from the desktop.

linux-denied = рабочая среда не разрешает это действие
linux-ended-question = рабочая среда закрыла запрос
linux-no-answer = рабочая среда не ответила
linux-portal-error = ошибка портала рабочего стола — { $why }
linux-disconnected = соединение прервано

## Global keyboard shortcuts

linux-no-keys = сочетания клавиш пока не заданы
linux-no-session = рабочая среда не открыла сеанс
linux-cannot-assign = рабочая среда не позволяет назначить сочетания клавиш

## The KDE Plasma share menu

linux-share-socket = меню «Поделиться» в KDE не указало сокет
linux-share-error = ошибка меню «Поделиться» в KDE — { $error }

## Starting at login and choosing a default browser

linux-watch-default = не удалось начать отслеживание списков приложений по умолчанию ({ $error })
# The reason given to the desktop when asking for permission to start at login.
linux-start-reason = Viareto открывает каждую ссылку в выбранном вами браузере.
# Description in the desktop entry for starting at login. Keep it on one line.
linux-start-comment = Открывает каждую ссылку в выбранном вами браузере
linux-no-home = нет домашней папки
# Why the Flatpak build cannot check the default.
linux-flatpak = изоляция Flatpak скрывает эти данные
linux-bus-start = шина сеанса не знает, как запустить приложение

## The clipboard

linux-clipboard-silent = программа, предоставляющая данные, не отвечает
linux-clipboard-hidden = рабочая среда показывает содержимое буфера обмена только активному окну
linux-clipboard-changes = другие программы постоянно меняют содержимое буфера обмена
linux-clipboard-busy = другая программа опередила Viareto
linux-clipboard-long = слишком большой объём данных
