### Messages from Windows

## Opening a link and reading the current session

# $name is an app. $scheme is a scheme such as https, without the colon.
win-scheme = { $name } принимает только ссылки, которые начинаются с { $scheme }:
win-no-lock = Windows не сообщает, заблокирован ли сеанс
win-no-focus = в этой версии Windows нет сеансов фокусировки
win-no-window = Windows не сообщает, какое окно активно
win-no-title = у приложения нет окна с заголовком
win-no-source = Windows не сообщает, какое приложение открыло ссылку

## The clipboard. $error comes from the system.

system-clipboard-error = буфер обмена недоступен ({ $error })
win-busy-clipboard = другая программа удерживает буфер обмена

## Starting at login. $error comes from Windows.

win-registry = ошибка реестра — { $error }
# $path names the program.
win-long-path = Windows не может запустить программу из-за длины пути { $path }
win-no-startup = Viareto отключено в разделе «Параметры» → «Приложения» → «Автозагрузка». Не удалось открыть этот раздел ({ $error })
# Invalid setting in the registry.
win-policy-value = ожидалась строка или число

## Default browser. $error comes from Windows.

# $program is the path to the app.
system-gone = программа { $program } больше не доступна
win-missing-entries = часть записей в реестре отсутствует
win-no-default = Viareto зарегистрировано, но открыть его страницу в параметрах не удалось ({ $error }). Выберите Viareto в разделе «Параметры» → «Приложения» → «Приложения по умолчанию»
