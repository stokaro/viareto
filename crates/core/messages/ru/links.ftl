### Problems with incoming links, commands and scripts

## Reading a link. $scheme is a scheme such as https, without the colon.

link-no-text = ссылка пуста
# $why is the parser message.
link-invalid = неверная ссылка — { $why }
link-refused-scheme = ссылки со схемой { $scheme }: не открываются
link-file-path = это путь к файлу

## Following a shortened link

# $host is a host name.
expand-duplicate = узел { $host } указан дважды
# $max_steps is the maximum number of redirects.
expand-too-many = превышен лимит перенаправлений ({ $max_steps })
# $target is quoted. $error comes from the parser.
expand-invalid = сервер перенаправляет на { $target } ({ $error })
expand-scheme = сервер перенаправляет на ссылку со схемой { $scheme }:

## In the log or a notification

source-not-said = отправитель не указал
# Stands in for a private or unrecognized link. Never disclose its address.
address-hidden = Ссылка
# Stands in for a file whose name should not be shown.
address-file = Файл

## Scripts and automation. $error comes from the parser.

# $text is quoted and escaped.
script-bad-link = скрипт вернул { $text } ({ $error })
context-invalid = неверный формат JSON ({ $error })
# Keep schema_version as written.
context-no-version = нет поля schema_version. Это не контекст Viareto
context-not-ours = неверный контекст Viareto ({ $error })
# $version is the file version. $schema_version is the supported version.
context-version = версия данных — { $version }, программа поддерживает версию { $schema_version }

## Commands in a viareto: link. Keep parameter names, values and symbols as written.
## $name is a command or parameter, $value is a parameter value.

command-empty = нет команды
command-fragment = встречается символ «#». Ссылку внутри команды нужно записать в процентной кодировке
command-no-link = нет ссылки для открытия
command-other-computer = файл находится на другом компьютере
command-no-private-profile = у приватного окна нет профиля
command-picker-app = одновременно запрошено окно выбора и указано приложение
command-unknown = команды «{ $name }» нет
command-parameter = у команды нет параметра «{ $name }». Ссылку внутри команды нужно записать в процентной кодировке
command-twice = параметр «{ $name }» указан дважды
command-switch = задайте для «{ $name }» 1 или 0 вместо «{ $value }»
command-sender = вместо «{ $value }» укажите для «from» значение «extension» или «share» либо пропустите этот параметр
# $most_links is the maximum number of links.
command-too-many = превышен лимит ссылок ({ $most_links })
# $link is a shortened address. $error is the reason.
command-bad-link = не удалось открыть «{ $link }» ({ $error })
command-scheme = можно открывать веб-страницы и файлы. Ссылки со схемой { $scheme }: не поддерживаются
# $own_scheme is viareto, without the colon.
command-nested = внутри есть ещё одна ссылка со схемой { $own_scheme }:
command-needs-app = для «{ $name }» нужен параметр «app» с названием браузера
# $app is an app name.
command-file-in-app = файл можно открыть только в браузере. Приложение { $app } для этого не подходит
